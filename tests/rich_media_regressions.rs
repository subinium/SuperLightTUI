//! Memory and per-frame cost of the rich-content and media widgets.
//!
//! Two rules are pinned down here: nothing these widgets retain may grow
//! without bound, and a frame that shows unchanged content must not redo the
//! work of preparing it (parsing markdown, copying or encoding an image).
//!
//! Work is observed through a counting global allocator: parsing a document
//! or copying an image allocates in proportion to its size, while replaying
//! an already prepared one does not. Counting only happens on the measuring
//! thread, and every test takes [`serial`] first because the caches under
//! test are process-wide.

#![allow(clippy::unwrap_used)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use slt::widgets::{StreamingMarkdownState, StreamingTextState};
use slt::{Context, TestBackend, ToastLevel, ToastState};

struct CountingAllocator;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);
/// Bytes currently allocated by the whole process.
static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    // Const-initialised, so reading it from the allocator never allocates.
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

fn measuring() -> bool {
    // `try_with` fails only during thread teardown, when nothing is measured.
    MEASURING.try_with(Cell::get).unwrap_or(false)
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if measuring() {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        LIVE_BYTES.fetch_add(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if measuring() {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size.saturating_sub(layout.size()), Ordering::Relaxed);
        }
        LIVE_BYTES.fetch_add(
            new_size as isize - layout.size() as isize,
            Ordering::Relaxed,
        );
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

/// Allocations made while a closure ran on this thread.
#[derive(Debug, Clone, Copy)]
struct Cost {
    allocations: usize,
    bytes: usize,
}

fn measure(work: impl FnOnce()) -> Cost {
    ALLOC_COUNT.store(0, Ordering::Relaxed);
    ALLOC_BYTES.store(0, Ordering::Relaxed);
    MEASURING.with(|flag| flag.set(true));
    work();
    MEASURING.with(|flag| flag.set(false));
    Cost {
        allocations: ALLOC_COUNT.load(Ordering::Relaxed),
        bytes: ALLOC_BYTES.load(Ordering::Relaxed),
    }
}

fn live_bytes() -> isize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

/// Serialises the tests of this file and starts each from empty caches.
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    Context::clear_markdown_cache();
    Context::clear_image_caches();
    slt::syntax::clear_highlight_cache();
    guard
}

/// Cost of the widget calls alone: the frame closure's part of one frame.
fn frame_cost(backend: &mut TestBackend, mut widgets: impl FnMut(&mut Context)) -> Cost {
    let mut cost = None;
    backend.render(|ui| cost = Some(measure(|| widgets(ui))));
    cost.unwrap()
}

/// A document of about `target_bytes` that uses every block kind.
fn document(target_bytes: usize) -> String {
    let mut doc = String::new();
    let mut section = 0usize;
    while doc.len() < target_bytes {
        doc.push_str(&format!("## Section {section}\n\n"));
        doc.push_str(
            "A paragraph with **bold**, *italic* and `code`, plus a [link](https://example.com) in it.\n",
        );
        doc.push_str("Plain paragraph text without any inline markup at all, repeated.\n\n");
        doc.push_str("- first **item**\n- second item\n1. numbered `one`\n2. numbered two\n\n");
        doc.push_str("> quoted text\n\n---\n\n");
        doc.push_str("| name | value |\n|------|-------|\n| a | **1** |\n| b | `2` |\n\n");
        doc.push_str(&format!(
            "```rust\nfn section_{section}() -> u32 {{\n    let value = {section};\n    println!(\"{{value}}\");\n    value + 1\n}}\n```\n\n"
        ));
        section += 1;
    }
    doc
}

/// `count` distinct RGBA images of `side` x `side` pixels.
fn images(count: usize, side: u32) -> Vec<Vec<u8>> {
    (0..count)
        .map(|image| {
            (0..(side * side * 4) as usize)
                .map(|byte| (byte * 31 + image * 17) as u8)
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// markdown
// ---------------------------------------------------------------------------

/// Parsing a document costs several allocations per line. A frame that
/// shows the same text again must only replay the parsed form.
#[test]
fn markdown_unchanged_frame_replays_instead_of_parsing() {
    let _serial = serial();
    let doc = document(256 * 1024);
    let mut backend = TestBackend::new(100, 40);

    let cold = frame_cost(&mut backend, |ui| {
        let _ = ui.markdown(&doc);
    });
    let warm = frame_cost(&mut backend, |ui| {
        let _ = ui.markdown(&doc);
    });
    eprintln!(
        "markdown {} bytes: cold {cold:?}, unchanged {warm:?}",
        doc.len()
    );

    assert!(
        warm.allocations * 3 < cold.allocations,
        "an unchanged frame must not parse again: cold {cold:?}, unchanged {warm:?}"
    );
    assert!(
        warm.bytes * 3 < cold.bytes,
        "an unchanged frame must not copy the document around: cold {cold:?}, unchanged {warm:?}"
    );
    // What is left is one `String` per recorded text command.
    assert!(
        warm.allocations < doc.len() / 4,
        "{} allocations for {} bytes",
        warm.allocations,
        doc.len()
    );
}

/// A response rendered with `markdown` while it streams in grows by a few
/// bytes per frame. Such a frame parses what follows the last finished
/// block, not the document.
#[test]
fn markdown_text_that_grows_is_parsed_from_its_last_finished_block() {
    let _serial = serial();
    let mut doc = document(256 * 1024);
    let mut backend = TestBackend::new(100, 40);

    let cold = frame_cost(&mut backend, |ui| {
        let _ = ui.markdown(&doc);
    });
    let mut grown = Vec::new();
    for token in [
        "The",
        " answer",
        " is",
        " **42**",
        ".\n",
        "\n```rust\nlet x",
        " = 1;",
    ] {
        doc.push_str(token);
        grown.push(frame_cost(&mut backend, |ui| {
            let _ = ui.markdown(&doc);
        }));
    }
    eprintln!(
        "markdown growing: cold {cold:?}, appended {:?}",
        grown.last()
    );
    for (step, cost) in grown.iter().enumerate() {
        assert!(
            cost.allocations * 3 < cold.allocations,
            "appended frame {step} parsed too much: cold {cold:?}, appended {cost:?}"
        );
    }

    // The grown document reads the same as one parsed from scratch.
    let streamed = backend.to_string();
    Context::clear_markdown_cache();
    let mut fresh = TestBackend::new(100, 40);
    fresh.render(|ui| {
        let _ = ui.markdown(&doc);
    });
    assert_eq!(streamed, fresh.to_string());
}

/// Many documents in one frame (a transcript, one `markdown` call per
/// message) must all stay cached, however many there are.
#[test]
fn markdown_frame_with_many_documents_keeps_all_of_them() {
    let _serial = serial();
    let messages: Vec<String> = (0..200)
        .map(|message| format!("### Message {message}\n\n{}", document(1024)))
        .collect();
    let mut backend = TestBackend::new(100, 40);
    let draw = |backend: &mut TestBackend| {
        frame_cost(backend, |ui| {
            for message in &messages {
                let _ = ui.markdown(message);
            }
        })
    };
    let cold = draw(&mut backend);
    let warm = draw(&mut backend);
    eprintln!(
        "markdown x{}: cold {cold:?}, unchanged {warm:?}",
        messages.len()
    );
    assert!(
        warm.allocations * 3 < cold.allocations,
        "200 documents in one frame must not evict each other: cold {cold:?}, unchanged {warm:?}"
    );
}

#[test]
fn clear_markdown_cache_releases_the_parsed_documents() {
    let _serial = serial();
    let doc = document(512 * 1024);
    let mut backend = TestBackend::new(100, 40);
    let baseline = live_bytes();
    backend.render(|ui| {
        let _ = ui.markdown(&doc);
    });
    let warm = frame_cost(&mut backend, |ui| {
        let _ = ui.markdown(&doc);
    });
    let held = live_bytes() - baseline;
    assert!(
        held > doc.len() as isize,
        "the parsed document is retained between frames ({held} bytes)"
    );

    Context::clear_markdown_cache();
    slt::syntax::clear_highlight_cache();
    let released = held - (live_bytes() - baseline);
    eprintln!("markdown cache held {held} bytes, clearing released {released}");
    assert!(
        released > doc.len() as isize,
        "clearing must give the parsed document back: held {held}, released {released}"
    );

    // And the next frame simply parses again.
    let reparsed = frame_cost(&mut backend, |ui| {
        let _ = ui.markdown(&doc);
    });
    assert!(reparsed.allocations > warm.allocations * 2);

    // Nothing outlives the caches and the backend.
    drop(backend);
    Context::clear_markdown_cache();
    slt::syntax::clear_highlight_cache();
    let leftover = live_bytes() - baseline;
    assert!(
        leftover < doc.len() as isize / 4,
        "{leftover} bytes still allocated after everything was released"
    );
}

// ---------------------------------------------------------------------------
// streaming markdown / streaming text
// ---------------------------------------------------------------------------

/// Splitting, classifying and tokenizing the lines of a stream happens once
/// per line, not once per frame, also long after the stream has ended.
#[test]
fn streaming_markdown_unchanged_frame_parses_nothing() {
    let _serial = serial();
    let mut state = StreamingMarkdownState::new();
    state.start();
    state.push(&document(256 * 1024));
    state.finish();
    let mut backend = TestBackend::new(100, 40);

    let cold = frame_cost(&mut backend, |ui| {
        let _ = ui.streaming_markdown(&mut state);
    });
    let warm = frame_cost(&mut backend, |ui| {
        let _ = ui.streaming_markdown(&mut state);
    });
    eprintln!(
        "streaming_markdown {} bytes: cold {cold:?}, unchanged {warm:?}",
        state.content.len()
    );
    assert!(
        warm.allocations * 2 < cold.allocations,
        "an unchanged frame must not parse again: cold {cold:?}, unchanged {warm:?}"
    );
    // One `String` per recorded text command, nothing per parsed token.
    assert!(
        warm.allocations < state.content.len() / 6,
        "{} allocations for {} bytes",
        warm.allocations,
        state.content.len()
    );
}

#[test]
fn streaming_markdown_appended_tokens_parse_only_the_tail() {
    let _serial = serial();
    let mut state = StreamingMarkdownState::new();
    state.start();
    state.push(&document(256 * 1024));
    let mut backend = TestBackend::new(100, 40);
    let cold = frame_cost(&mut backend, |ui| {
        let _ = ui.streaming_markdown(&mut state);
    });

    let mut streamed = String::new();
    for token in [
        "The",
        " answer",
        " is",
        " **42**",
        ".\n",
        "```rust\n",
        "let x = \"a",
        "b\";\n",
    ] {
        state.push(token);
        let cost = frame_cost(&mut backend, |ui| {
            let _ = ui.streaming_markdown(&mut state);
        });
        assert!(
            cost.allocations * 2 < cold.allocations,
            "token {token:?} parsed too much: cold {cold:?}, appended {cost:?}"
        );
        streamed = backend.to_string();
    }
    assert!(state.in_code_block);
    assert_eq!(state.code_block_lang, "rust");

    // Same screen as a state that received the whole text at once.
    let mut whole = StreamingMarkdownState::new();
    whole.start();
    whole.push(&state.content);
    // Match the blink phase: the cursor is part of the screen.
    let mut fresh = TestBackend::new(100, 40);
    for _ in 0..9 {
        fresh.render(|ui| {
            let _ = ui.streaming_markdown(&mut whole);
        });
    }
    assert_eq!(streamed, fresh.to_string());
}

/// `streaming_text` hands its content to the layout as a single text
/// command: one copy, no per-line or per-word work in the widget.
#[test]
fn streaming_text_records_one_copy_of_its_content() {
    let _serial = serial();
    let mut state = StreamingTextState::new();
    state.push(&document(256 * 1024));
    let mut backend = TestBackend::new(100, 40);
    backend.render(|ui| {
        let _ = ui.streaming_text(&mut state);
    });
    let cost = frame_cost(&mut backend, |ui| {
        let _ = ui.streaming_text(&mut state);
    });
    assert_eq!(cost.allocations, 1, "{cost:?}");
    assert!(cost.bytes < state.content.len() + 4096, "{cost:?}");
}

/// The parsed lines a stream keeps are derived from its content: a bounded
/// multiple of it, released as soon as the stream is cleared.
#[test]
fn streaming_markdown_parsed_lines_are_proportional_and_released_by_clear() {
    let _serial = serial();
    let mut state = StreamingMarkdownState::new();
    state.push(&document(256 * 1024));
    let content = state.content.len() as isize;
    let mut backend = TestBackend::new(100, 40);
    backend.render(|ui| {
        let _ = ui.streaming_markdown(&mut state);
    });

    let held = live_bytes();
    // `clear` keeps the content's buffer, so what it frees is the parse.
    state.clear();
    let parsed = held - live_bytes();
    eprintln!("streaming_markdown keeps {parsed} bytes of parsed lines for {content} bytes");
    assert!(parsed > 0, "finished lines are kept between frames");
    assert!(
        parsed < 16 * content,
        "{parsed} bytes of parsed lines for {content} bytes of content"
    );
}

/// Text that is edited rather than appended to leaves one cached document
/// per version behind. Those belong to earlier frames and are evicted down
/// to the budget.
#[test]
fn markdown_documents_of_earlier_frames_are_evicted_down_to_the_budget() {
    let _serial = serial();
    let template = document(16 * 1024);
    let mut backend = TestBackend::new(100, 40);
    // Settle everything that is allocated once: the backend's own frame
    // storage and the highlighted code blocks every version shares.
    for _ in 0..2 {
        backend.render(|ui| {
            let _ = ui.markdown(&template);
        });
    }
    let baseline = live_bytes();
    let one_document = {
        let before = live_bytes();
        let edited = format!("# Probe\n\n{template}");
        backend.render(|ui| {
            let _ = ui.markdown(&edited);
        });
        live_bytes() - before
    };
    let versions = 400isize;
    for version in 0..versions {
        let edited = format!("# Version {version}\n\n{template}");
        backend.render(|ui| {
            let _ = ui.markdown(&edited);
        });
    }
    let held = live_bytes() - baseline;
    eprintln!("one cached document: {one_document} bytes; after {versions} versions: {held} bytes");
    assert!(
        one_document * versions > 3 * 16 * 1024 * 1024,
        "the versions together must exceed the budget for this to test anything"
    );
    // 64 documents or 16 MiB, whichever is hit first.
    assert!(
        held < 20 * 1024 * 1024,
        "{held} bytes retained after {versions} versions of a 16 KiB document"
    );
}

// ---------------------------------------------------------------------------
// images
// ---------------------------------------------------------------------------

/// The image caches keep 16 entries between views. A cache that evicts on
/// every insert loses all of a 17-image frame, one image at a time, and
/// copies all 17 again on the next frame; entries of the frame being built
/// are exempt from eviction so that this cannot happen.
#[test]
fn seventeen_images_in_one_frame_are_prepared_once() {
    let _serial = serial();
    let side = 64u32;
    let thumbnails = images(17, side);
    let image_bytes = (side * side * 4) as usize;
    let mut backend = TestBackend::new(120, 40);
    let draw = |backend: &mut TestBackend| {
        frame_cost(backend, |ui| {
            for rgba in &thumbnails {
                let _ = ui.kitty_image(rgba, side, side, 6, 3);
            }
        })
    };

    let cold = draw(&mut backend);
    assert!(
        cold.bytes >= 17 * image_bytes,
        "first frame copies each image: {cold:?}"
    );
    for frame in 0..3 {
        let warm = draw(&mut backend);
        eprintln!("17 images, frame {frame}: {warm:?} (cold {cold:?})");
        assert!(
            warm.bytes < image_bytes,
            "frame {frame} prepared images again: {} bytes allocated, one image is {image_bytes}",
            warm.bytes
        );
    }
}

/// An image heavier than the whole between-views budget (32 MiB) is still
/// cached while it is on screen, not copied in full on every frame.
#[test]
fn image_larger_than_the_cache_budget_is_prepared_once() {
    let _serial = serial();
    let (width, height) = (3000u32, 2800u32);
    let rgba = vec![0x5au8; (width * height * 4) as usize];
    assert!(rgba.len() > 32 * 1024 * 1024);
    let mut backend = TestBackend::new(40, 12);
    let draw = |backend: &mut TestBackend| {
        frame_cost(backend, |ui| {
            let _ = ui.kitty_image(&rgba, width, height, 30, 10);
        })
    };
    let cold = draw(&mut backend);
    assert!(cold.bytes >= rgba.len());
    let warm = draw(&mut backend);
    eprintln!("33.6 MB image: cold {cold:?}, unchanged {warm:?}");
    assert!(
        warm.bytes < 64 * 1024,
        "an unchanged oversized image was copied again: {warm:?}"
    );
}

/// Frames that each show a different image must not pile the old ones up:
/// only the current frame's entries are exempt from the budget.
#[test]
fn images_of_earlier_frames_are_evicted_down_to_the_budget() {
    let _serial = serial();
    let side = 1024u32;
    let image_bytes = (side * side * 4) as isize;
    let mut backend = TestBackend::new(40, 12);
    let mut frame = vec![0u8; image_bytes as usize];
    let baseline = live_bytes();
    for step in 0..40u8 {
        // A player decoding into the same buffer: same address, new pixels.
        frame.fill(step);
        frame[0] = step.wrapping_mul(7);
        backend.render(|ui| {
            let _ = ui.kitty_image(&frame, side, side, 30, 10);
        });
    }
    let held = live_bytes() - baseline;
    eprintln!("40 frames of 4 MiB video: {held} bytes retained");
    // Budget: 32 MiB or 16 entries per cache, whichever is hit first.
    assert!(
        held <= 8 * image_bytes + 1024 * 1024,
        "retained {held} bytes after 40 distinct {image_bytes}-byte frames"
    );
    // The last frame is what is on screen.
    backend.render(|ui| {
        let _ = ui.kitty_image(&frame, side, side, 30, 10);
    });
    assert!(!backend.to_string().trim().is_empty());
}

/// Once an image view is closed no image widget runs, so nothing would
/// ever evict its pixels: the app releases them explicitly.
#[test]
fn clear_image_caches_releases_the_prepared_pixels() {
    let _serial = serial();
    let side = 512u32;
    let pictures = images(8, side);
    let total = (pictures.len() * (side * side * 4) as usize) as isize;
    let mut backend = TestBackend::new(120, 40);
    let baseline = live_bytes();
    backend.render(|ui| {
        for rgba in &pictures {
            let _ = ui.kitty_image(rgba, side, side, 10, 5);
        }
    });
    // The view closes: later frames draw no image at all.
    for _ in 0..3 {
        backend.render(|ui| {
            ui.text("no images here");
        });
    }
    let held = live_bytes() - baseline;
    assert!(
        held >= total,
        "prepared pixels stay cached: {held} of {total}"
    );

    Context::clear_image_caches();
    let after = live_bytes() - baseline;
    eprintln!("image caches held {held} bytes, {after} after clearing");
    assert!(
        after < total / 8,
        "clearing must release the pixels: {after} of {total} bytes still held"
    );

    // Drawing again works and prepares again.
    let again = frame_cost(&mut backend, |ui| {
        let _ = ui.kitty_image(&pictures[0], side, side, 10, 5);
    });
    assert!(again.bytes >= (side * side * 4) as usize);
}

/// Deciding which graphics protocol to use depends on about thirty
/// environment variables. They are read once per session, not once per
/// image widget call.
#[test]
fn image_widget_calls_do_not_read_the_environment_each_time() {
    let _serial = serial();
    let side = 16u32;
    let rgba = images(1, side).remove(0);
    let mut backend = TestBackend::new(120, 40);
    let calls = 200usize;
    let draw = |backend: &mut TestBackend| {
        frame_cost(backend, |ui| {
            for _ in 0..calls {
                let _ = ui.kitty_image(&rgba, side, side, 2, 1);
            }
        })
    };
    let _ = draw(&mut backend);
    let warm = draw(&mut backend);
    eprintln!("{calls} image calls: {warm:?}");
    // One boxed draw closure per call is all an already prepared image
    // needs; an environment read adds a `String` per variable that is set.
    assert!(
        warm.allocations <= calls * 2,
        "{} allocations for {calls} image calls",
        warm.allocations
    );
}

// ---------------------------------------------------------------------------
// syntax highlighting
// ---------------------------------------------------------------------------

#[cfg(feature = "syntax-rust")]
#[test]
fn clear_highlight_cache_releases_the_highlighted_code() {
    let _serial = serial();
    let theme = slt::Theme::dark();
    let code = "fn item(value: u32) -> u32 { value + 1 } // comment\n".repeat(2000);
    let baseline = live_bytes();
    let lines = slt::syntax::highlight_code(&code, "rust", &theme).unwrap();
    let returned = live_bytes() - baseline;
    drop(lines);
    let held = live_bytes() - baseline;
    eprintln!(
        "highlighting {} bytes of source: {returned} bytes returned, {held} bytes cached",
        code.len()
    );
    // Highlighted output is several times its source, and all of it counts.
    assert!(held > 4 * code.len() as isize, "cache holds {held} bytes");

    slt::syntax::clear_highlight_cache();
    let after = live_bytes() - baseline;
    assert!(
        after < code.len() as isize,
        "clearing must release the highlighted code: {after} bytes still held"
    );
    assert!(slt::syntax::highlight_code(&code, "rust", &theme).is_some());
}

/// Highlighted code is an order of magnitude larger than its source, so the
/// highlight cache budgets what it actually holds, not source bytes.
#[cfg(feature = "syntax-rust")]
#[test]
fn highlight_cache_stays_within_its_budget_of_retained_bytes() {
    let _serial = serial();
    let theme = slt::Theme::dark();
    let baseline = live_bytes();
    // Distinct blocks of ~100 KiB of source, each several MiB once
    // highlighted.
    for block in 0..24 {
        let code =
            format!("fn item_{block}(value: u32) -> u32 {{ value + {block} }}\n").repeat(2200);
        let _ = slt::syntax::highlight_code(&code, "rust", &theme);
    }
    let held = live_bytes() - baseline;
    eprintln!("highlight cache retains {held} bytes after 24 blocks");
    assert!(
        held <= 20 * 1024 * 1024,
        "the cache budget is 16 MiB of retained bytes, {held} are held"
    );
    slt::syntax::clear_highlight_cache();
}

// ---------------------------------------------------------------------------
// toasts
// ---------------------------------------------------------------------------

/// Toasts are pushed from anywhere, also while the screen that shows them
/// is not rendered, so pushing itself drops what has expired and bounds the
/// queue.
#[test]
fn toasts_pushed_without_rendering_do_not_accumulate() {
    let _serial = serial();
    let mut toasts = ToastState::new();
    for tick in 0..100_000u64 {
        toasts.info(format!("event {tick}"), tick);
    }
    // `info` shows for 30 ticks: at tick 99_999 only the last 30 are alive.
    assert_eq!(toasts.messages.len(), 30);
    assert_eq!(toasts.messages[0].text, "event 99970");
    assert_eq!(toasts.messages[29].text, "event 99999");

    // Toasts that never expire are bounded by the queue limit instead.
    let mut sticky = ToastState::new();
    for event in 0..10_000u64 {
        sticky.push(format!("sticky {event}"), ToastLevel::Error, 5, u64::MAX);
    }
    assert_eq!(sticky.messages.len(), ToastState::MAX_MESSAGES);
    assert_eq!(sticky.messages.last().unwrap().text, "sticky 9999");
    assert_eq!(
        sticky.messages[0].text,
        format!("sticky {}", 10_000 - ToastState::MAX_MESSAGES)
    );

    // Rendering still shows what is alive.
    let mut backend = TestBackend::new(40, 80);
    backend.render(|ui| {
        ui.toast(&mut sticky);
    });
    backend.assert_contains("sticky 9999");
}
