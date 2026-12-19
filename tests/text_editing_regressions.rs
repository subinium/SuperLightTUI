//! Per-keystroke and per-frame cost of the text editing widgets on large
//! documents, plus the behaviour those costs must not change.
//!
//! The cost tests count heap allocations (calls and requested bytes) made by
//! one frame with a counting global allocator. A frame that copies or
//! re-wraps a 1 MB document shows up as tens of thousands of allocations or
//! megabytes requested, so the budgets below sit orders of magnitude under
//! the document size and far above the frame's fixed overhead.
//!
//! The counters are thread-local: only the thread inside [`measure`] counts,
//! so tests in this file can run in parallel.

#![allow(clippy::unwrap_used)]
#![allow(unused_must_use)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use proptest::prelude::*;
use slt::event::Event;
use slt::widgets::{TextInputState, TextareaState};
use slt::{CodeEditorState, EventBuilder, KeyCode, KeyModifiers, Response, TestBackend};

struct CountingAllocator;

thread_local! {
    // Const-initialised and without destructors, so the allocator can read
    // them on every allocation without allocating itself.
    static MEASURING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

fn record(size: usize) {
    // `try_with` fails only during thread teardown, when nothing is measured.
    if MEASURING.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCS.try_with(|count| count.set(count.get() + 1));
        let _ = BYTES.try_with(|bytes| bytes.set(bytes.get() + size));
    }
}

// SAFETY: every method forwards to `System` with the caller's arguments; the
// only addition is a thread-local counter update, which never allocates.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // A growing buffer may be copied whole, so charge its new size.
        record(new_size);
        // SAFETY: same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

/// Heap traffic of one measured closure.
#[derive(Debug, Clone, Copy)]
struct Cost {
    allocs: usize,
    bytes: usize,
}

fn measure<R>(label: &str, f: impl FnOnce() -> R) -> (R, Cost) {
    ALLOCS.with(|count| count.set(0));
    BYTES.with(|bytes| bytes.set(0));
    MEASURING.with(|on| on.set(true));
    let result = f();
    MEASURING.with(|on| on.set(false));
    let cost = Cost {
        allocs: ALLOCS.with(Cell::get),
        bytes: BYTES.with(Cell::get),
    };
    eprintln!(
        "[{label}] allocations = {}, bytes = {}",
        cost.allocs, cost.bytes
    );
    (result, cost)
}

/// Rows of the large test document.
const ROWS: usize = 20_000;
/// Bytes per row: 20,000 rows of 50 bytes are 1 MB of text.
const ROW_BYTES: usize = 50;
/// Allocation calls one frame may make on the large document. A frame that
/// clones the rows makes at least `ROWS` of them.
const MAX_FRAME_ALLOCS: usize = 400;
/// Bytes one frame may request on the large document (the document is 1 MB;
/// its soft-wrap layout is about as large again).
const MAX_FRAME_BYTES: usize = 64 * 1024;

fn document() -> String {
    let row = "abcdefghi ".repeat(ROW_BYTES / 10);
    let mut text = format!("{row}\n").repeat(ROWS);
    text.pop();
    text
}

fn assert_cheap(label: &str, cost: Cost) {
    assert!(
        cost.allocs <= MAX_FRAME_ALLOCS && cost.bytes <= MAX_FRAME_BYTES,
        "{label}: {} allocations / {} bytes in one frame of a {} byte document \
         (budget {MAX_FRAME_ALLOCS} / {MAX_FRAME_BYTES})",
        cost.allocs,
        cost.bytes,
        ROWS * ROW_BYTES,
    );
}

fn key(code: KeyCode) -> Vec<Event> {
    EventBuilder::new().key_code(code).build()
}

fn key_with(code: KeyCode, modifiers: KeyModifiers) -> Vec<Event> {
    EventBuilder::new().key_with(code, modifiers).build()
}

fn ctrl(ch: char) -> Vec<Event> {
    key_with(KeyCode::Char(ch), KeyModifiers::CONTROL)
}

fn paste(text: &str) -> Vec<Event> {
    EventBuilder::new().paste(text).build()
}

/// One focused textarea frame.
fn area_frame(tb: &mut TestBackend, state: &mut TextareaState, events: Vec<Event>) -> Response {
    let mut response = Response::none();
    tb.render_with_events(events, 0, 1, |ui| {
        response = ui.textarea(state, 10);
    });
    response
}

/// One focused code editor frame.
fn editor_frame(
    tb: &mut TestBackend,
    state: &mut CodeEditorState,
    wrap: bool,
    events: Vec<Event>,
) -> Response {
    let mut response = Response::none();
    tb.render_with_events(events, 0, 1, |ui| {
        // 40 cells leave 32 for the text, so every 50-cell row wraps.
        response = ui.code_editor(state).wrap(wrap).w(40).h(10).show();
    });
    response
}

/// The edits a keystroke budget must cover, each as its own frame.
fn editing_frames() -> Vec<(&'static str, Vec<Event>)> {
    vec![
        ("char", key(KeyCode::Char('x'))),
        ("second char", key(KeyCode::Char('y'))),
        ("backspace", key(KeyCode::Backspace)),
        ("delete", key(KeyCode::Delete)),
        ("enter", key(KeyCode::Enter)),
        ("join rows", key(KeyCode::Backspace)),
        ("kill line", ctrl('k')),
        ("paste", paste("pasted\ntext")),
        ("undo", ctrl('z')),
        ("redo", ctrl('y')),
        ("copy without selection", ctrl('c')),
        ("left", key(KeyCode::Left)),
        ("down", key(KeyCode::Down)),
    ]
}

// ── textarea ─────────────────────────────────────────────────────────────

fn large_textarea(wrap: Option<u32>) -> (TestBackend, TextareaState) {
    let mut state = TextareaState::new();
    state.wrap_width = wrap;
    state.set_value(document());
    state.cursor_row = ROWS / 2;
    state.cursor_col = 7;
    let mut tb = TestBackend::new(80, 12);
    // Geometry, focus and the one document copy undo history keeps from the
    // first recorded edit are set up before anything is measured. That copy
    // is brought up to date when the next step is recorded, so a second
    // edit lets its row vector grow past the original row count too.
    area_frame(&mut tb, &mut state, vec![]);
    area_frame(&mut tb, &mut state, paste("warm\nup"));
    area_frame(&mut tb, &mut state, paste("x"));
    area_frame(&mut tb, &mut state, vec![]);
    (tb, state)
}

#[test]
fn textarea_keystroke_does_not_copy_the_document() {
    let (mut tb, mut state) = large_textarea(None);
    for (label, events) in editing_frames() {
        let before = state.lines.len();
        let (_, cost) = measure(label, || area_frame(&mut tb, &mut state, events));
        assert_cheap(label, cost);
        assert!(state.lines.len().abs_diff(before) <= 1, "{label}");
    }
}

#[test]
fn textarea_idle_frame_cost_is_independent_of_document_size() {
    for wrap in [None, Some(30)] {
        let (mut tb, mut state) = large_textarea(wrap);
        let (_, cost) = measure("textarea idle", || area_frame(&mut tb, &mut state, vec![]));
        assert_cheap("textarea idle", cost);
    }
}

/// With mouse motion reporting on, every pointer move is an event in the
/// frame; it must not re-wrap the document.
#[test]
fn wrapped_textarea_pointer_and_navigation_frames_reuse_the_wrap_layout() {
    let (mut tb, mut state) = large_textarea(Some(30));
    let frames: Vec<(&str, Vec<Event>)> = vec![
        ("pointer move", EventBuilder::new().mouse_move(5, 3).build()),
        (
            "pointer move again",
            EventBuilder::new().mouse_move(6, 4).build(),
        ),
        ("click", EventBuilder::new().click(4, 2).build()),
        ("drag", EventBuilder::new().drag(9, 4).build()),
        ("release", EventBuilder::new().mouse_up(9, 4).build()),
        ("up", key(KeyCode::Up)),
        ("down", key(KeyCode::Down)),
        ("shift+down", key_with(KeyCode::Down, KeyModifiers::SHIFT)),
    ];
    for (label, events) in frames {
        let (_, cost) = measure(label, || area_frame(&mut tb, &mut state, events));
        assert_cheap(label, cost);
    }
}

#[test]
fn wrapped_textarea_keystroke_rewraps_only_the_edited_rows() {
    let (mut tb, mut state) = large_textarea(Some(30));
    for (label, events) in editing_frames() {
        let (_, cost) = measure(label, || area_frame(&mut tb, &mut state, events));
        assert_cheap(label, cost);
    }
}

/// The reused layout must still follow every change to the text, whichever
/// way it was made.
#[test]
fn wrapped_textarea_layout_follows_edits_and_direct_line_changes() {
    let mut state = TextareaState::new().word_wrap(4);
    state.set_value("aaaaaa\nbb\ncccccccc");
    let mut tb = TestBackend::new(12, 12);
    area_frame(&mut tb, &mut state, vec![]);
    tb.assert_line_contains(1, "aa");
    tb.assert_line_contains(2, "bb");
    tb.assert_line_contains(4, "cccc");

    // An edit in the middle shifts the rows after it.
    state.cursor_row = 1;
    state.cursor_col = 2;
    area_frame(&mut tb, &mut state, paste("bbbb\nX"));
    assert_eq!(state.lines, vec!["aaaaaa", "bbbbbb", "X", "cccccccc"]);
    tb.assert_line_contains(2, "bbbb");
    tb.assert_line_contains(3, "bb");
    tb.assert_line_contains(4, "X");
    tb.assert_line_contains(5, "cccc");
    tb.assert_line_contains(6, "cccc");

    // Direct changes: same byte length, a removed row, an appended row.
    state.lines[0] = "\u{d55c}\u{d55c}".to_string();
    area_frame(&mut tb, &mut state, vec![]);
    tb.assert_line_contains(0, "\u{d55c}\u{d55c}");
    tb.assert_line_contains(1, "bbbb");
    state.lines.remove(1);
    state.cursor_row = 0;
    state.cursor_col = 0;
    area_frame(&mut tb, &mut state, vec![]);
    tb.assert_line_contains(1, "X");
    tb.assert_line_contains(2, "cccc");
    state.lines.push("dd".to_string());
    state.lines.insert(0, "zzzzz".to_string());
    area_frame(&mut tb, &mut state, vec![]);
    tb.assert_line_contains(0, "zzzz");
    tb.assert_line_contains(1, "z");
    tb.assert_line_contains(2, "\u{d55c}\u{d55c}");
    tb.assert_line_contains(3, "X");
    tb.assert_line_contains(6, "dd");

    state.wrap_width = Some(8);
    area_frame(&mut tb, &mut state, vec![]);
    tb.assert_line_contains(0, "zzzzz");
    tb.assert_line_contains(3, "cccccccc");
    tb.assert_line_contains(4, "dd");
}

/// Cell widths follow `RunConfig::ambiguous_wide`, so a layout built under
/// one setting is not reused under the other.
#[test]
fn wrapped_layout_follows_the_ambiguous_width_setting() {
    let mut narrow = TestBackend::new(20, 6);
    let mut wide =
        TestBackend::new(20, 6).with_run_config(slt::RunConfig::default().ambiguous_wide(true));
    // U+2192 is East Asian Ambiguous: one cell by default, two when wide.
    let mut state = TextareaState::new().word_wrap(4);
    state.set_value("\u{2192}\u{2192}\u{2192}\u{2192}\nend");
    area_frame(&mut narrow, &mut state, vec![]);
    narrow.assert_line_contains(1, "end");
    area_frame(&mut wide, &mut state, vec![]);
    wide.assert_line_contains(1, "\u{2192}\u{2192}");
    wide.assert_line_contains(2, "end");
    area_frame(&mut narrow, &mut state, vec![]);
    narrow.assert_line_contains(1, "end");

    let mut editor = CodeEditorState::new("\u{2192}\u{2192}\u{2192}\u{2192}\nend");
    let mut frame = |tb: &mut TestBackend| {
        tb.render_with_events(vec![], 0, 1, |ui| {
            ui.code_editor(&mut editor)
                .wrap(true)
                .line_numbers(false)
                .w(4)
                .h(4)
                .show();
        });
    };
    frame(&mut narrow);
    narrow.assert_line_contains(1, "end");
    frame(&mut wide);
    wide.assert_line_contains(2, "end");
    frame(&mut narrow);
    narrow.assert_line_contains(1, "end");
}

// ── code editor ──────────────────────────────────────────────────────────

fn large_editor(wrap: bool) -> (TestBackend, CodeEditorState) {
    let mut state = CodeEditorState::new(document());
    state.set_cursor(ROWS / 2, 7);
    let mut tb = TestBackend::new(80, 12);
    editor_frame(&mut tb, &mut state, wrap, vec![]);
    editor_frame(&mut tb, &mut state, wrap, paste("warm\nup"));
    editor_frame(&mut tb, &mut state, wrap, paste("x"));
    editor_frame(&mut tb, &mut state, wrap, vec![]);
    (tb, state)
}

#[test]
fn code_editor_keystroke_does_not_copy_the_document() {
    let (mut tb, mut state) = large_editor(false);
    let mut frames = editing_frames();
    frames.push(("tab", key(KeyCode::Tab)));
    frames.push(("shift+tab", key(KeyCode::BackTab)));
    for (label, events) in frames {
        let (_, cost) = measure(label, || editor_frame(&mut tb, &mut state, false, events));
        assert_cheap(label, cost);
    }
}

#[test]
fn wrapped_code_editor_reuses_the_wrap_layout_between_frames() {
    let (mut tb, mut state) = large_editor(true);
    let frames: Vec<(&str, Vec<Event>)> = vec![
        ("idle", vec![]),
        ("idle again", vec![]),
        (
            "pointer move",
            EventBuilder::new().mouse_move(12, 3).build(),
        ),
        ("click", EventBuilder::new().click(12, 2).build()),
        ("release", EventBuilder::new().mouse_up(12, 2).build()),
        ("up", key(KeyCode::Up)),
        ("down", key(KeyCode::Down)),
        ("page down", key(KeyCode::PageDown)),
    ];
    for (label, events) in frames {
        let (_, cost) = measure(label, || editor_frame(&mut tb, &mut state, true, events));
        assert_cheap(label, cost);
    }
}

#[test]
fn wrapped_code_editor_keystroke_rewraps_only_the_edited_rows() {
    let (mut tb, mut state) = large_editor(true);
    let mut frames = editing_frames();
    frames.push(("tab", key(KeyCode::Tab)));
    frames.push(("shift+tab", key(KeyCode::BackTab)));
    for (label, events) in frames {
        let (_, cost) = measure(label, || editor_frame(&mut tb, &mut state, true, events));
        assert_cheap(label, cost);
    }
}

/// The wrapped editor's layout depends on the text, the text width (which
/// the gutter narrows as the line count grows) and the tab width.
#[test]
fn wrapped_code_editor_layout_follows_text_width_and_tab_width() {
    let frame = |tb: &mut TestBackend, state: &mut CodeEditorState, width: u32| {
        tb.render_with_events(vec![], 0, 1, |ui| {
            ui.code_editor(state)
                .wrap(true)
                .line_numbers(false)
                .w(width)
                .h(8)
                .show();
        });
    };
    let mut tb = TestBackend::new(40, 10);
    let mut state = CodeEditorState::new("abcdefgh\na\tx\nzz").tab_width(4);
    frame(&mut tb, &mut state, 6);
    frame(&mut tb, &mut state, 6);
    tb.assert_line_contains(0, "abcdef");
    tb.assert_line_contains(1, "gh");
    tb.assert_line_contains(2, "a   x");
    tb.assert_line_contains(3, "zz");

    // Narrower text: the tab row no longer fits on one line.
    frame(&mut tb, &mut state, 4);
    tb.assert_line_contains(0, "abcd");
    tb.assert_line_contains(1, "efgh");
    tb.assert_line_contains(2, "a");
    tb.assert_line_contains(3, "x");
    tb.assert_line_contains(4, "zz");

    // A smaller tab width with the same text and width: it fits again.
    let mut state = state.tab_width(2);
    frame(&mut tb, &mut state, 4);
    tb.assert_line_contains(2, "a x");
    tb.assert_line_contains(3, "zz");

    // Direct change through `textarea_mut`, keeping every byte length.
    state.textarea_mut().lines[0] = "\u{d55c}\u{d55c}gh".to_string();
    frame(&mut tb, &mut state, 4);
    tb.assert_line_contains(0, "\u{d55c}\u{d55c}");
    tb.assert_line_contains(1, "gh");
    tb.assert_line_contains(2, "a x");

    // A gutter that widens with the line count narrows the text.
    let mut tb = TestBackend::new(40, 14);
    let mut state = CodeEditorState::new("abcdefgh\n2\n3\n4\n5\n6\n7\n8\n9");
    let mut numbered = |state: &mut CodeEditorState, events: Vec<Event>| {
        tb.render_with_events(events, 0, 1, |ui| {
            ui.code_editor(state).wrap(true).w(12).h(12).show();
        });
        tb.to_string_trimmed()
    };
    numbered(&mut state, vec![]);
    let nine = numbered(&mut state, vec![]);
    assert!(nine.contains("1 │ abcdefgh"), "{nine}");
    state.set_cursor(8, 1);
    let ten = numbered(&mut state, key(KeyCode::Enter));
    assert_eq!(state.line_count(), 10);
    assert!(ten.contains(" 1 │ abcdefg\n"), "{ten}");
    assert!(ten.contains("   │ h"), "{ten}");
}

// ── text input ───────────────────────────────────────────────────────────

/// A single-line value far larger than the visible field.
const VALUE_BYTES: usize = 64 * 1024;
/// Bytes one text input frame may request with that value.
const MAX_INPUT_FRAME_BYTES: usize = 8 * 1024;

#[test]
fn text_input_frame_without_edits_does_not_copy_the_value() {
    let mut first = TextInputState::new();
    first.set_value("a".repeat(VALUE_BYTES));
    first.cursor = 0;
    let mut second = TextInputState::new();
    let mut tb = TestBackend::new(40, 8);
    let frames: Vec<(&str, usize, Vec<Event>)> = vec![
        ("unfocused", 1, vec![]),
        ("focused idle", 0, vec![]),
        ("focused navigation", 0, key(KeyCode::Right)),
        (
            "focused pointer move",
            0,
            EventBuilder::new().mouse_move(3, 1).build(),
        ),
    ];
    tb.render_with_events(vec![], 1, 2, |ui| {
        ui.text_input(&mut first);
        ui.text_input(&mut second);
    });
    for (label, focus, events) in frames {
        let mut changed = true;
        let (_, cost) = measure(label, || {
            tb.render_with_events(events, focus, 2, |ui| {
                changed = ui.text_input(&mut first).changed;
                ui.text_input(&mut second);
            });
        });
        assert!(!changed, "{label}");
        assert!(
            cost.bytes <= MAX_INPUT_FRAME_BYTES,
            "{label}: {} allocations / {} bytes in one frame of a {VALUE_BYTES} byte value",
            cost.allocs,
            cost.bytes,
        );
    }
    tb.assert_contains("aaaa");
}

/// The rendered window (scroll, mask, caret, selection) is unchanged by
/// rendering without collecting the whole value.
#[test]
fn text_input_renders_the_same_window_for_long_values() {
    let mut tb = TestBackend::new(14, 3);
    let mut state = TextInputState::new();
    state.set_value("0123456789abcdefghij");
    let mut frame = |state: &mut TextInputState, events: Vec<Event>| {
        tb.render_with_events(events, 0, 1, |ui| {
            ui.text_input(state);
        });
        tb.line(1)
    };
    let mut seen = Vec::new();
    // Cursor at the end, at the start and inside the value.
    seen.push(frame(&mut state, vec![]));
    state.cursor = 0;
    seen.push(frame(&mut state, vec![]));
    state.cursor = 12;
    seen.push(frame(&mut state, vec![]));
    state.masked = true;
    seen.push(frame(&mut state, vec![]));
    state.masked = false;
    // A selection that starts left of the visible window.
    seen.push(frame(
        &mut state,
        key_with(KeyCode::Home, KeyModifiers::SHIFT),
    ));
    seen.push(frame(
        &mut state,
        key_with(KeyCode::End, KeyModifiers::SHIFT),
    ));
    // Wide clusters crossing the left edge keep their cells as padding.
    state.set_value("\u{d55c}\u{d55c}\u{d55c}\u{d55c}\u{d55c}\u{d55c}\u{d55c}x");
    seen.push(frame(&mut state, vec![]));
    state.cursor = 6;
    seen.push(frame(&mut state, vec![]));
    // An out-of-range cursor is clamped to the end.
    state.cursor = usize::MAX;
    seen.push(frame(&mut state, vec![]));
    // A combining cluster and an empty value with a placeholder.
    state.set_value(
        "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}z",
    );
    state.cursor = 9;
    seen.push(frame(&mut state, vec![]));
    state.clear();
    state.placeholder = "type here now".into();
    seen.push(frame(&mut state, vec![]));
    assert_eq!(seen, EXPECTED_WINDOWS, "{seen:#?}");
}

/// What `text_input` rendered for these states before it stopped collecting
/// the whole value every frame.
const EXPECTED_WINDOWS: [&str; 11] = [
    "│ bcdefghij\u{258e} │",
    "│ \u{258e}012345678 │",
    "│ 3456789ab\u{258e} │",
    "│ \u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{258e} │",
    "│ \u{258e}012345678 │",
    "│ bcdefghij\u{258e} │",
    "│ \u{d55c}\u{d55c}\u{d55c}\u{d55c}x\u{258e} │",
    "│  \u{d55c}\u{d55c}\u{d55c}\u{d55c}\u{258e} │",
    "│ \u{d55c}\u{d55c}\u{d55c}\u{d55c}x\u{258e} │",
    "│ e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}\u{258e} │",
    "│ \u{258e}type here │",
];

// ── frame times (printed, not asserted) ──────────────────────────────────

/// Median wall time of `frames` runs of `frame`, in microseconds.
fn median_micros(frames: usize, mut frame: impl FnMut(usize)) -> u128 {
    let mut times: Vec<u128> = (0..frames)
        .map(|index| {
            let start = std::time::Instant::now();
            frame(index);
            start.elapsed().as_micros()
        })
        .collect();
    times.sort_unstable();
    times[times.len() / 2]
}

/// Prints the median frame time of each scenario on the 1 MB document.
/// Ignored by default because it asserts nothing; run it in release:
///
/// ```sh
/// cargo test --release --test text_editing_regressions -- --ignored --nocapture frame_times
/// ```
#[test]
#[ignore = "prints timings instead of asserting; run with --ignored --nocapture"]
fn frame_times_on_a_large_document() {
    const FRAMES: usize = 41;
    let typed = |index: usize| {
        key(KeyCode::Char(if index.is_multiple_of(2) {
            'x'
        } else {
            ' '
        }))
    };
    let moved = |index: usize| {
        EventBuilder::new()
            .mouse_move(3 + (index % 5) as u32, 2)
            .build()
    };
    for wrap in [None, Some(30)] {
        let (mut tb, mut state) = large_textarea(wrap);
        let idle = median_micros(FRAMES, |_| {
            area_frame(&mut tb, &mut state, vec![]);
        });
        let pointer = median_micros(FRAMES, |index| {
            area_frame(&mut tb, &mut state, moved(index));
        });
        let keystroke = median_micros(FRAMES, |index| {
            area_frame(&mut tb, &mut state, typed(index));
        });
        let navigation = median_micros(FRAMES, |index| {
            let code = if index.is_multiple_of(2) {
                KeyCode::Up
            } else {
                KeyCode::Down
            };
            area_frame(&mut tb, &mut state, key(code));
        });
        eprintln!(
            "textarea wrap={wrap:?}: idle {idle} us, pointer move {pointer} us, \
             keystroke {keystroke} us, up/down {navigation} us"
        );
    }
    let (mut tb, mut state) = large_textarea(None);
    state.max_length = Some(10 * ROWS * ROW_BYTES);
    let limited = median_micros(FRAMES, |index| {
        area_frame(&mut tb, &mut state, typed(index));
    });
    eprintln!("textarea with a max_length far above the text: keystroke {limited} us");
    for wrap in [false, true] {
        let (mut tb, mut state) = large_editor(wrap);
        let idle = median_micros(FRAMES, |_| {
            editor_frame(&mut tb, &mut state, wrap, vec![]);
        });
        let pointer = median_micros(FRAMES, |index| {
            editor_frame(&mut tb, &mut state, wrap, moved(index));
        });
        let keystroke = median_micros(FRAMES, |index| {
            editor_frame(&mut tb, &mut state, wrap, typed(index));
        });
        eprintln!(
            "code_editor wrap={wrap}: idle {idle} us, pointer move {pointer} us, \
             keystroke {keystroke} us"
        );
    }
    let mut input = TextInputState::new();
    input.set_value("a".repeat(VALUE_BYTES));
    input.cursor = 0;
    let mut other = TextInputState::new();
    let mut tb = TestBackend::new(40, 8);
    let unfocused = median_micros(FRAMES, |_| {
        tb.render_with_events(vec![], 1, 2, |ui| {
            ui.text_input(&mut input);
            ui.text_input(&mut other);
        });
    });
    eprintln!("text_input {VALUE_BYTES} bytes: unfocused frame {unfocused} us");
}

// ── `changed` stays the exact net result of the frame ────────────────────

/// Every kind of event the editing widgets react to.
fn editing_event(code: u8) -> Vec<Event> {
    const SHIFT: KeyModifiers = KeyModifiers::SHIFT;
    match code {
        0 => key(KeyCode::Char('x')),
        1 => key(KeyCode::Char('{')),
        2 => key(KeyCode::Char(' ')),
        3 => key(KeyCode::Enter),
        4 => key(KeyCode::Backspace),
        5 => key(KeyCode::Delete),
        6 => key(KeyCode::Left),
        7 => key(KeyCode::Right),
        8 => key(KeyCode::Up),
        9 => key(KeyCode::Down),
        10 => key(KeyCode::Home),
        11 => key(KeyCode::End),
        12 => key_with(KeyCode::Left, SHIFT),
        13 => key_with(KeyCode::Right, SHIFT),
        14 => key_with(KeyCode::Up, SHIFT),
        15 => key_with(KeyCode::Down, SHIFT),
        16 => ctrl('a'),
        17 => ctrl('x'),
        18 => ctrl('z'),
        19 => ctrl('y'),
        20 => key_with(
            KeyCode::Char('Z'),
            KeyModifiers(KeyModifiers::CONTROL.0 | KeyModifiers::SHIFT.0),
        ),
        21 => ctrl('k'),
        22 => paste("ab"),
        23 => paste("p\n  q\nr"),
        24 => key(KeyCode::Tab),
        25 => key(KeyCode::BackTab),
        26 => key(KeyCode::PageDown),
        27 => key(KeyCode::PageUp),
        28 => EventBuilder::new().click(3, 1).build(),
        29 => EventBuilder::new().drag(6, 2).mouse_up(6, 2).build(),
        30 => key_with(KeyCode::Left, KeyModifiers::CONTROL),
        31 => key_with(KeyCode::End, SHIFT),
        _ => ctrl('c'),
    }
}

/// Split `codes` into frames at the positions flagged in `breaks`.
fn batches(codes: &[u8], breaks: &[bool]) -> Vec<Vec<Event>> {
    let mut out = vec![Vec::new()];
    for (index, &code) in codes.iter().enumerate() {
        if breaks.get(index).copied().unwrap_or(false) {
            out.push(Vec::new());
        }
        if let Some(batch) = out.last_mut() {
            batch.extend(editing_event(code));
        }
    }
    out
}

const SOURCE: &str = "fn main() {\n    let x = (1);\n}\n\n\tend of a longer line that wraps";

proptest! {
    #![proptest_config(ProptestConfig::with_cases(192))]

    #[test]
    fn textarea_changed_is_the_net_result_of_the_frame(
        codes in proptest::collection::vec(0u8..33, 0..48),
        breaks in proptest::collection::vec(any::<bool>(), 48),
        wrap in proptest::option::of(3u32..12),
        max in proptest::option::of(40usize..80),
    ) {
        let mut tb = TestBackend::new(40, 12);
        let mut state = TextareaState::new();
        state.wrap_width = wrap;
        state.max_length = max;
        state.set_value(SOURCE);
        area_frame(&mut tb, &mut state, vec![]);
        for events in batches(&codes, &breaks) {
            let before = state.lines.clone();
            let response = area_frame(&mut tb, &mut state, events.clone());
            prop_assert_eq!(
                response.changed,
                state.lines != before,
                "events {:?} on {:?}",
                events,
                before
            );
        }
    }

    #[test]
    fn code_editor_changed_is_the_net_result_of_the_frame(
        codes in proptest::collection::vec(0u8..33, 0..48),
        breaks in proptest::collection::vec(any::<bool>(), 48),
        wrap in any::<bool>(),
        hard_tabs in any::<bool>(),
    ) {
        let mut tb = TestBackend::new(40, 12);
        let mut state = CodeEditorState::new(SOURCE).hard_tabs(hard_tabs);
        let mut frame = |state: &mut CodeEditorState, events: Vec<Event>| {
            let mut response = Response::none();
            tb.render_with_events(events, 0, 1, |ui| {
                response = ui.code_editor(state).wrap(wrap).w(16).h(8).show();
            });
            response
        };
        frame(&mut state, vec![]);
        for events in batches(&codes, &breaks) {
            let before = state.lines().to_vec();
            let response = frame(&mut state, events.clone());
            prop_assert_eq!(
                response.changed,
                state.lines() != before.as_slice(),
                "events {:?} on {:?}",
                events,
                before
            );
        }
    }

    /// A wrapped textarea that reuses and patches its layout renders exactly
    /// like a clone of it, which starts without a layout.
    #[test]
    fn wrapped_textarea_renders_like_a_state_without_cached_layout(
        codes in proptest::collection::vec(0u8..33, 0..40),
        breaks in proptest::collection::vec(any::<bool>(), 40),
        width in 3u32..12,
    ) {
        let mut tb = TestBackend::new(40, 12);
        let mut state = TextareaState::new().word_wrap(width);
        state.set_value(SOURCE);
        area_frame(&mut tb, &mut state, vec![]);
        for events in batches(&codes, &breaks) {
            area_frame(&mut tb, &mut state, events);
            // `Tab` moves focus and leaves the events after it for the next
            // frame; let them arrive before comparing.
            while tb.has_pending_input() {
                area_frame(&mut tb, &mut state, vec![]);
            }
            let mut fresh = state.clone();
            let mut fresh_tb = TestBackend::new(40, 12);
            area_frame(&mut fresh_tb, &mut fresh, vec![]);
            area_frame(&mut tb, &mut state, vec![]);
            prop_assert_eq!(tb.to_string_trimmed(), fresh_tb.to_string_trimmed());
            prop_assert_eq!(
                (state.cursor_row, state.cursor_col, state.scroll_offset),
                (fresh.cursor_row, fresh.cursor_col, fresh.scroll_offset)
            );
        }
    }

    #[test]
    fn wrapped_code_editor_renders_like_a_state_without_cached_layout(
        codes in proptest::collection::vec(0u8..33, 0..40),
        breaks in proptest::collection::vec(any::<bool>(), 40),
        width in 8u32..20,
        hard_tabs in any::<bool>(),
    ) {
        let frame = |tb: &mut TestBackend, state: &mut CodeEditorState, events: Vec<Event>| {
            tb.render_with_events(events, 0, 1, |ui| {
                ui.code_editor(state).wrap(true).w(width).h(8).show();
            });
        };
        let mut tb = TestBackend::new(40, 12);
        let mut state = CodeEditorState::new(SOURCE).hard_tabs(hard_tabs);
        frame(&mut tb, &mut state, vec![]);
        for events in batches(&codes, &breaks) {
            frame(&mut tb, &mut state, events);
            while tb.has_pending_input() {
                frame(&mut tb, &mut state, vec![]);
            }
            let mut fresh = state.clone();
            let mut fresh_tb = TestBackend::new(40, 12);
            frame(&mut fresh_tb, &mut fresh, vec![]);
            frame(&mut tb, &mut state, vec![]);
            prop_assert_eq!(tb.to_string_trimmed(), fresh_tb.to_string_trimmed());
            prop_assert_eq!(state.cursor(), fresh.cursor());
        }
    }

    #[test]
    fn text_input_changed_is_the_net_result_of_the_frame(
        codes in proptest::collection::vec(0u8..33, 0..40),
        breaks in proptest::collection::vec(any::<bool>(), 40),
        max in proptest::option::of(4usize..12),
    ) {
        let mut tb = TestBackend::new(30, 12);
        let mut state = TextInputState::new();
        state.max_length = max;
        state.set_value("ab");
        state.set_suggestions(vec!["abacus".into(), "abx yz".into(), "x".into()]);
        for events in batches(&codes, &breaks) {
            let before = state.value.clone();
            let mut response = Response::none();
            tb.render_with_events(events.clone(), 0, 1, |ui| {
                response = ui.text_input(&mut state);
            });
            prop_assert_eq!(
                response.changed,
                state.value != before,
                "events {:?} on {:?}",
                events,
                before
            );
        }
    }
}
