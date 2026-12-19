//! Regression tests for the render core: cell storage, the diff flush, text
//! truncation, and the geometry and chart-axis helpers around them.
//!
//! Allocation counts use a counting global allocator scoped to the measuring
//! thread, so the tests stay exact when the harness runs them in parallel.

#![allow(clippy::unwrap_used)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use slt::{Buffer, HalfBlockImage, Rect, Style, TestBackend};
use unicode_width::UnicodeWidthStr;

struct CountingAllocator;

thread_local! {
    // Const-initialised, so reading them never allocates (the allocator below
    // reads them on every allocation).
    static MEASURING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // `try_with` fails only during thread teardown, when nothing is measured.
        let _ = MEASURING.try_with(|measuring| {
            if measuring.get() {
                let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

/// Run `f` and return its result with the number of heap allocations (and
/// growing reallocations) it made on this thread.
fn count_allocations<R>(f: impl FnOnce() -> R) -> (R, usize) {
    ALLOCATIONS.with(|count| count.set(0));
    MEASURING.with(|measuring| measuring.set(true));
    let result = f();
    MEASURING.with(|measuring| measuring.set(false));
    (result, ALLOCATIONS.with(Cell::get))
}

/// Every grapheme must own exactly the cells its display width covers: a
/// leading cell followed by `width - 1` continuation cells, and no
/// continuation cell outside such a run. The flush relies on this to know
/// which columns a glyph paints.
fn assert_clusters_own_their_columns(buf: &Buffer) {
    for y in buf.area.y..buf.area.bottom() {
        let mut x = buf.area.x;
        while x < buf.area.right() {
            let cell = buf.get(x, y);
            assert!(
                !cell.is_continuation(),
                "orphan continuation cell at ({x}, {y})"
            );
            let width = (UnicodeWidthStr::width(cell.symbol.as_str()).max(1)) as u32;
            for col in x + 1..x + width {
                assert!(
                    col < buf.area.right() && buf.get(col, y).is_continuation(),
                    "{:?} at ({x}, {y}) is {width} columns wide but column {col} holds {:?}",
                    cell.symbol,
                    buf.try_get(col, y).map(|cell| cell.symbol.as_str()),
                );
            }
            x += width;
        }
    }
}

// ---------------------------------------------------------------------------
// Flush: multi-scalar grapheme clusters
// ---------------------------------------------------------------------------

/// Allocations of one full-screen flush of an 80x24 buffer filled with
/// `symbol` (`columns` cells wide), after a warm-up flush sized the buffers.
#[cfg(feature = "crossterm")]
fn full_redraw_flush_allocations(symbol: &str, columns: u32) -> usize {
    let area = Rect::new(0, 0, 80, 24);
    let mut current = Buffer::empty(area);
    let mut previous = Buffer::empty(area);
    let mut cells = 0usize;
    for y in 0..area.height {
        for x in (0..area.width).step_by(columns as usize) {
            current.set_string(x, y, symbol, Style::new());
            cells += 1;
        }
    }
    let mut sink: Vec<u8> = Vec::with_capacity(1 << 16);
    let mut run_buf = String::with_capacity(1 << 16);
    let mut flush = |sink: &mut Vec<u8>, run_buf: &mut String| {
        sink.clear();
        slt::__bench_flush_buffer_diff_mut_with_buf(
            sink,
            &mut current,
            &mut previous,
            slt::ColorDepth::TrueColor,
            run_buf,
        )
        .unwrap();
    };
    flush(&mut sink, &mut run_buf);
    let ((), allocations) = count_allocations(|| flush(&mut sink, &mut run_buf));

    let text = String::from_utf8(sink).unwrap();
    assert_eq!(
        text.matches(symbol).count(),
        cells,
        "every {symbol:?} cell must reach the terminal"
    );
    allocations
}

#[cfg(feature = "crossterm")]
#[test]
fn flushing_multi_scalar_clusters_does_not_allocate() {
    // Combining mark, Thai syllable (two columns), ZWJ emoji, flag, and the
    // single-scalar forms that were already borrowed.
    for (symbol, columns) in [
        ("e\u{301}", 1),
        ("กำ", 2),
        ("👩\u{200D}💻", 2),
        ("🇰🇷", 2),
        ("a", 1),
        ("世", 2),
    ] {
        assert_eq!(
            full_redraw_flush_allocations(symbol, columns),
            0,
            "flushing a screen of {symbol:?} allocated"
        );
    }
}

/// A cell symbol written straight into the public field is still sanitized
/// on its way to the terminal.
#[cfg(feature = "crossterm")]
#[test]
fn flush_still_sanitizes_directly_written_symbols() {
    let area = Rect::new(0, 0, 6, 1);
    let mut current = Buffer::empty(area);
    let mut previous = Buffer::empty(area);
    current.get_mut(0, 0).symbol = "\x1b]52;c;x".into();
    current.get_mut(1, 0).symbol = "ab".into();
    current.get_mut(2, 0).symbol = format!("e{}", "\u{301}".repeat(40)).into();
    let mut raw = Vec::new();
    slt::__bench_flush_buffer_diff_mut(
        &mut raw,
        &mut current,
        &mut previous,
        slt::ColorDepth::TrueColor,
    )
    .unwrap();
    let text = String::from_utf8(raw).unwrap();
    assert!(!text.contains("]52"), "{text:?}");
    assert!(text.contains("\u{FFFD}a"), "{text:?}");
    assert!(!text.contains("ab"), "{text:?}");
    // The over-long cluster is cut to the 32-byte cell budget: 'e' + 15 marks.
    assert_eq!(text.matches('\u{301}').count(), 15, "{text:?}");
}

// ---------------------------------------------------------------------------
// Zero-width suffixes must not change how many columns a cluster owns
// ---------------------------------------------------------------------------

#[test]
fn zero_width_suffix_does_not_widen_a_cluster_over_its_neighbour() {
    // "3" + VS16 is an emoji presentation sequence, two columns wide.
    assert_eq!(UnicodeWidthStr::width("3\u{fe0f}"), 2);

    let mut split = Buffer::empty(Rect::new(0, 0, 4, 1));
    split.set_string(0, 0, "3", Style::new());
    split.set_string(1, 0, "\u{fe0f}1", Style::new());
    assert_clusters_own_their_columns(&split);
    assert_eq!(split.get(1, 0).symbol, "1");

    // Written as one string the cluster reserves its second column.
    let mut joined = Buffer::empty(Rect::new(0, 0, 4, 1));
    joined.set_string(0, 0, "3\u{fe0f}1", Style::new());
    assert_clusters_own_their_columns(&joined);
    assert_eq!(joined.get(0, 0).symbol, "3\u{fe0f}");
    assert!(joined.get(1, 0).is_continuation());
    assert_eq!(joined.get(2, 0).symbol, "1");

    // `set_char` takes the same path.
    let mut chars = Buffer::empty(Rect::new(0, 0, 4, 1));
    chars.set_char(0, 0, '#', Style::new());
    chars.set_char(1, 0, '\u{fe0f}', Style::new());
    assert_clusters_own_their_columns(&chars);
}

#[test]
fn zero_width_suffix_does_not_narrow_a_wide_cluster() {
    // U+231A is two columns wide; the text presentation selector makes it one.
    assert_eq!(UnicodeWidthStr::width("\u{231a}"), 2);
    assert_eq!(UnicodeWidthStr::width("\u{231a}\u{fe0e}"), 1);

    let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
    buf.set_string(0, 0, "\u{231a}", Style::new());
    buf.set_char(2, 0, '\u{fe0e}', Style::new());
    assert_clusters_own_their_columns(&buf);
}

#[test]
fn zero_width_suffix_that_keeps_the_width_still_combines() {
    let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
    buf.set_string(0, 0, "e", Style::new());
    buf.set_string(1, 0, "\u{301}x", Style::new());
    assert_eq!(buf.get(0, 0).symbol, "e\u{301}");
    assert_eq!(buf.get(1, 0).symbol, "x");
    assert_clusters_own_their_columns(&buf);
}

#[cfg(feature = "crossterm")]
#[test]
fn split_variation_selector_does_not_erase_the_next_cell_on_screen() {
    let area = Rect::new(0, 0, 4, 1);
    let mut previous = Buffer::empty(area);
    previous.set_string(0, 0, "31", Style::new());
    let mut current = Buffer::empty(area);
    current.set_string(0, 0, "3", Style::new());
    current.set_string(1, 0, "\u{fe0f}1", Style::new());

    let mut raw = Vec::new();
    slt::__bench_flush_buffer_diff_mut(
        &mut raw,
        &mut current,
        &mut previous,
        slt::ColorDepth::TrueColor,
    )
    .unwrap();
    let text = String::from_utf8(raw).unwrap();
    // The "1" in column 2 is unchanged, so nothing may be painted over it.
    assert!(
        !text.contains("\x1b[1;2H "),
        "flush blanked the unchanged neighbour: {text:?}"
    );
}

#[test]
fn row_of_texts_split_inside_a_cluster_keeps_both_texts() {
    let mut tb = TestBackend::new(8, 1);
    tb.render(|ui| {
        let _ = ui.row(|ui| {
            ui.text("3");
            ui.text("\u{fe0f}1");
        });
    });
    assert_clusters_own_their_columns(tb.buffer());
    assert_eq!(tb.buffer().get(1, 0).symbol, "1");
}

// ---------------------------------------------------------------------------
// Truncated text
// ---------------------------------------------------------------------------

#[test]
fn truncated_text_allocates_no_more_than_plain_text() {
    const LONG: &str = "the quick brown fox jumps over the lazy dog and keeps on running";
    const TEXTS: usize = 20;
    let mut tb = TestBackend::new(40, 24);
    let plain = |tb: &mut TestBackend| {
        tb.render(|ui| {
            for _ in 0..TEXTS {
                ui.text(LONG);
            }
        });
    };
    plain(&mut tb);
    plain(&mut tb);
    let ((), plain_allocations) = count_allocations(|| plain(&mut tb));

    let truncated = |tb: &mut TestBackend| {
        tb.render(|ui| {
            for _ in 0..TEXTS {
                ui.text(LONG).truncate();
            }
        });
    };
    truncated(&mut tb);
    truncated(&mut tb);
    let ((), truncated_allocations) = count_allocations(|| truncated(&mut tb));
    eprintln!("plain = {plain_allocations}, truncated = {truncated_allocations}");

    tb.assert_line(0, "the quick brown fox jumps over the lazy…");
    assert!(
        truncated_allocations <= plain_allocations,
        "{TEXTS} truncated texts allocated {truncated_allocations} times per frame, \
         {TEXTS} plain texts {plain_allocations}"
    );
}

#[test]
fn truncation_cuts_on_grapheme_boundaries_and_keeps_alignment() {
    let mut tb = TestBackend::new(12, 6);
    tb.render(|ui| {
        ui.text("abcdefghij").w(6).truncate();
        // A wide glyph that does not fit before the ellipsis is dropped whole.
        ui.text("ab世界cd").w(4).truncate();
        ui.text("🇰🇷🇰🇷🇰🇷").w(4).truncate();
        ui.text("e\u{301}e\u{301}e\u{301}e\u{301}").w(3).truncate();
        ui.text("abcdefghij").w(6).truncate().align(slt::Align::End);
        ui.text("ab世界cd").w(4).truncate().align(slt::Align::End);
    });
    tb.assert_line(0, "abcde…");
    tb.assert_line(1, "ab…");
    tb.assert_line(2, "🇰🇷…");
    tb.assert_line(3, "e\u{301}e\u{301}…");
    tb.assert_line(4, "abcde…");
    // "ab…" is three columns in a four-column node: end alignment shifts it.
    tb.assert_line(5, " ab…");
    assert_clusters_own_their_columns(tb.buffer());
}

#[cfg(feature = "bidi")]
#[test]
fn truncated_rtl_text_is_still_reordered_as_one_line() {
    // Reference: the same truncated line written as one string.
    let mut expected = Buffer::empty(Rect::new(0, 0, 8, 1));
    expected.set_string(0, 0, "\u{5e9}\u{5dc}\u{5d5}\u{5dd}\u{2026}", Style::new());

    let mut tb = TestBackend::new(8, 1);
    tb.render(|ui| {
        ui.text("\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd}")
            .w(5)
            .truncate();
    });
    for x in 0..8 {
        assert_eq!(
            tb.buffer().get(x, 0).symbol,
            expected.get(x, 0).symbol,
            "column {x}"
        );
    }
}

// ---------------------------------------------------------------------------
// Hyperlinked cells
// ---------------------------------------------------------------------------

const LONG_URL: &str = "https://example.com/docs/reference/widgets#hyperlinks";

#[test]
fn relinking_the_same_cells_each_frame_reuses_the_link_storage() {
    assert_eq!(LONG_URL.len(), 53);
    let text = "x".repeat(60);
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
    let frame = |buf: &mut Buffer| {
        buf.reset();
        for y in 0..20 {
            buf.set_string_linked(0, y, &text, Style::new(), LONG_URL);
        }
    };
    frame(&mut buf);
    frame(&mut buf);
    let ((), allocations) = count_allocations(|| frame(&mut buf));
    eprintln!("linked frame allocations = {allocations}");

    for y in 0..20 {
        for x in 0..60 {
            assert_eq!(buf.get(x, y).hyperlink.as_deref(), Some(LONG_URL));
        }
        assert_eq!(buf.get(60, y).hyperlink, None);
    }
    assert_eq!(
        allocations, 0,
        "a steady frame of 1200 linked cells must not allocate per cell"
    );
}

#[test]
fn frames_mixing_link_lengths_settle_to_no_allocations() {
    let long_url = format!("https://example.com/{}", "segment/".repeat(24));
    let text = "z".repeat(20);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
    // Written column by column, so cells are relinked in a different order
    // than the reset walks them and get back strings of the other length.
    let frame = |buf: &mut Buffer| {
        buf.reset();
        for (x, url) in [(0, LONG_URL), (20, long_url.as_str())] {
            for y in 0..10 {
                buf.set_string_linked(x, y, &text, Style::new(), url);
            }
        }
    };
    for _ in 0..8 {
        frame(&mut buf);
    }
    let ((), allocations) = count_allocations(|| frame(&mut buf));
    assert_eq!(buf.get(19, 9).hyperlink.as_deref(), Some(LONG_URL));
    assert_eq!(buf.get(20, 9).hyperlink.as_deref(), Some(long_url.as_str()));
    assert_eq!(allocations, 0);
}

#[test]
fn recycled_link_storage_never_leaks_a_stale_url() {
    const OTHER: &str = "https://example.org/another/target/that/is/also/long/enough";
    const SHORT: &str = "https://e.x/s";
    let mut buf = Buffer::empty(Rect::new(0, 0, 12, 3));
    buf.set_string_linked(0, 0, "first", Style::new(), LONG_URL);
    buf.set_string_linked(0, 1, "wide世界", Style::new(), LONG_URL);

    buf.reset();
    assert!(buf.content.iter().all(|cell| cell.hyperlink.is_none()));

    buf.set_string_linked(2, 0, "ab", Style::new(), OTHER);
    buf.set_string_linked(0, 1, "cd", Style::new(), SHORT);
    buf.set_string(0, 2, "plain", Style::new());
    assert_eq!(buf.get(2, 0).hyperlink.as_deref(), Some(OTHER));
    assert_eq!(buf.get(3, 0).hyperlink.as_deref(), Some(OTHER));
    assert_eq!(buf.get(0, 1).hyperlink.as_deref(), Some(SHORT));
    assert_eq!(buf.get(1, 1).hyperlink.as_deref(), Some(SHORT));
    let linked = buf
        .content
        .iter()
        .filter(|cell| cell.hyperlink.is_some())
        .count();
    assert_eq!(linked, 4);

    // Overwriting a linked cell with plain text drops the link.
    buf.set_string(2, 0, "z", Style::new());
    assert_eq!(buf.get(2, 0).hyperlink, None);
    // An invalid URL is rejected and leaves the text unlinked.
    buf.set_string_linked(0, 2, "bad", Style::new(), "https://e.x/\x1b]52;c;x\x07");
    assert_eq!(buf.get(0, 2).symbol, "b");
    assert_eq!(buf.get(0, 2).hyperlink, None);
}

#[test]
fn link_widget_frames_do_not_allocate_per_cell() {
    let label = "y".repeat(60);
    let mut tb = TestBackend::new(80, 24);
    let frame = |tb: &mut TestBackend| {
        tb.render(|ui| {
            for _ in 0..20 {
                ui.link(label.as_str(), LONG_URL);
            }
        });
    };
    frame(&mut tb);
    frame(&mut tb);
    let ((), allocations) = count_allocations(|| frame(&mut tb));
    eprintln!("link widget frame allocations = {allocations}");
    assert_eq!(tb.buffer().get(59, 19).hyperlink.as_deref(), Some(LONG_URL));
    // 1200 linked cells; the budget leaves room for the per-widget strings.
    assert!(
        allocations < 200,
        "20 link widgets allocated {allocations} times in one frame"
    );
}

// ---------------------------------------------------------------------------
// Trait coverage of the re-exported render types
// ---------------------------------------------------------------------------

#[test]
fn buffer_debug_is_a_summary_not_a_cell_dump() {
    let mut buf = Buffer::empty(Rect::new(2, 1, 80, 24));
    buf.set_string(2, 1, "hello", Style::new());
    let debug = format!("{buf:?}");
    assert!(debug.starts_with("Buffer"), "{debug}");
    assert!(debug.contains("1920"), "cell count missing: {debug}");
    assert!(debug.contains("80") && debug.contains("24"), "{debug}");
    assert!(debug.len() < 400, "{} bytes: {debug}", debug.len());
}

#[test]
fn half_block_image_is_debug_clone_and_comparable() {
    let image = HalfBlockImage::from_rgb(&[255, 0, 0, 0, 0, 255], 1, 1);
    let copy = image.clone();
    assert_eq!(image, copy);
    assert_ne!(image, HalfBlockImage::from_rgb(&[0; 6], 1, 1));
    assert!(format!("{image:?}").contains("HalfBlockImage"));
}

// ---------------------------------------------------------------------------
// Rect::positions
// ---------------------------------------------------------------------------

#[test]
fn positions_of_an_empty_rect_is_an_empty_iterator() {
    for rect in [
        Rect::new(0, 0, 0, u32::MAX),
        Rect::new(7, 3, 0, 1_000_000_000),
        Rect::new(0, 0, u32::MAX, 0),
        Rect::new(5, 5, 0, 0),
    ] {
        // The upper bound proves no row is left to walk, without walking them.
        assert_eq!(rect.positions().size_hint(), (0, Some(0)), "{rect:?}");
        assert_eq!(rect.positions().next(), None, "{rect:?}");
        assert_eq!(rect.positions().count(), 0, "{rect:?}");
    }
    assert_eq!(Rect::new(1, 2, 2, 2).positions().count(), 4);
}

// ---------------------------------------------------------------------------
// Chart axis labels
// ---------------------------------------------------------------------------

#[test]
fn chart_with_huge_values_keeps_its_plot_area() {
    let data = [(0.0, 1.0e300), (1.0, 2.0e300), (2.0, 3.0e300)];
    let mut tb = TestBackend::new(60, 12);
    tb.render(|ui| {
        let _ = ui.scatter(&data, 60, 12);
    });
    let screen = tb.to_string_trimmed();
    eprintln!("{screen}");
    assert!(
        !screen.contains("0000000000"),
        "axis labels are written out in full:\n{screen}"
    );
    assert!(screen.contains("e300"), "no exponent label:\n{screen}");
}
