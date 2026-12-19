//! Steady-state heap use of long-running apps.
//!
//! A TUI runs for hours, so anything that retains a little per frame is a
//! leak even when every individual allocation is eventually reachable. Each
//! scenario below renders a few thousand frames and compares the bytes that
//! are live at the middle and at the end of the measured window: caches,
//! arenas and interaction maps may fill up during warm-up, but once warm the
//! live heap has to stay where it is.
//!
//! The binary holds a single `#[test]` on purpose. The counting allocator is
//! process-wide, and a second test running on another thread would show up
//! in the numbers.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, Ordering};

use slt::event::Event;
use std::time::Duration;

use slt::widgets::{
    ListState, RichLogState, ScreenState, StaticOutput, StreamingMarkdownState, StreamingTextState,
    TableState, TextInputState, TextareaState, ToastLevel, ToastState,
};
use slt::{EventBuilder, KeyCode, TestBackend};

struct LiveBytes;

static LIVE: AtomicI64 = AtomicI64::new(0);

// SAFETY: every method forwards to `System` with the caller's arguments; the
// only addition is a lock-free atomic counter update, which never allocates.
unsafe impl GlobalAlloc for LiveBytes {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as i64, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as i64, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as i64, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_add(new_size as i64 - layout.size() as i64, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: LiveBytes = LiveBytes;

/// Frames rendered before measuring, so caches and arenas reach their size.
const WARM_UP: usize = 1_200;
/// Frames in each half of the measured window. Every scenario repeats with a
/// period that divides this, so the two measurements are taken at the same
/// point of its cycle and compare like with like.
const HALF: usize = 1_200;
/// Growth tolerated across the second half. A real per-frame leak of even
/// one small string adds tens of kilobytes over `HALF` frames; a container
/// that happens to cross a capacity step once adds far less than this.
const SLACK_BYTES: i64 = 4 * 1024;

/// Runs `step` for the warm-up and both halves, and returns how many bytes
/// the live heap grew by between the middle and the end.
fn growth(mut step: impl FnMut(usize)) -> i64 {
    for frame in 0..WARM_UP + HALF {
        step(frame);
    }
    let middle = LIVE.load(Ordering::Relaxed);
    for frame in WARM_UP + HALF..WARM_UP + 2 * HALF {
        step(frame);
    }
    LIVE.load(Ordering::Relaxed) - middle
}

/// A different input every frame, cycling through the kinds a run loop sees.
fn events_for(frame: usize) -> Vec<Event> {
    let builder = EventBuilder::new();
    match frame % 16 {
        0 => builder.key_code(KeyCode::Tab).build(),
        1 => builder.key_code(KeyCode::Right).build(),
        2 => builder.key('a').build(),
        3 => builder
            .mouse_move((frame % 100) as u32, (frame % 30) as u32)
            .build(),
        4 => builder
            .click((frame % 97) as u32, (frame % 29) as u32)
            .build(),
        5 => builder.scroll_down(10, 10).build(),
        6 => builder.scroll_up(10, 10).build(),
        7 => builder.key_code(KeyCode::Down).build(),
        8 => builder.key_code(KeyCode::Enter).build(),
        9 => builder.paste("pasted text").build(),
        10 => builder.key_code(KeyCode::Esc).build(),
        11 => builder.key_code(KeyCode::BackTab).build(),
        12 => builder.key_code(KeyCode::Left).build(),
        13 => builder.key_code(KeyCode::Backspace).build(),
        _ => Vec::new(),
    }
}

#[test]
fn live_heap_is_flat_once_an_app_is_warm() {
    let mut report: Vec<(&str, i64)> = Vec::new();

    // Text that never repeats: width, wrap and shaping caches must be bounded.
    {
        let mut tb = TestBackend::new(100, 30);
        let grew = growth(|frame| {
            tb.render(|ui| {
                ui.text(format!("line {frame} wide 한글 {}", frame * 7919));
                ui.text(format!("{frame} lorem ipsum dolor sit amet {}", frame * 31))
                    .wrap();
            });
        });
        report.push(("unique text every frame", grew));
    }

    // Names that never repeat: group, focus, tooltip and link registries are
    // per-frame and must not remember names from earlier frames.
    {
        let mut tb = TestBackend::new(100, 30);
        let grew = growth(|frame| {
            tb.run_with_events(events_for(frame), |ui| {
                let _ = ui.group(&format!("group-{frame}")).col(|ui| {
                    ui.text("in group");
                });
                let _ = ui.register_focusable_named(&format!("focus-{frame}"));
                let _ = ui.button(format!("button {frame}"));
                ui.tooltip(format!("tip {frame}"));
                ui.link(
                    format!("link {frame}"),
                    format!("https://example.com/{frame}"),
                );
            });
        });
        report.push(("unique names every frame", grew));
    }

    // Keyed hook state with a fixed key set is reused, not re-created.
    {
        let mut tb = TestBackend::new(100, 30);
        let grew = growth(|_| {
            tb.render(|ui| {
                for row in 0..20 {
                    let count = ui.use_state_keyed(format!("row-{row}"), || 0u64);
                    *count.get_mut(ui) += 1;
                }
            });
        });
        report.push(("keyed state, fixed keys", grew));
    }

    // Issue #510: keyed state whose keys never repeat (rows keyed by an id
    // that only grows, a window sliding down a feed) grows by one slot per
    // key until the app releases the rows it no longer shows.
    {
        let mut tb = TestBackend::new(100, 30);
        let grew = growth(|frame| {
            tb.render(|ui| {
                for id in frame..frame + 20 {
                    let expanded = ui.use_state_keyed(format!("feed::row-{id}"), || false);
                    *expanded.get_mut(ui) ^= true;
                }
                let first_shown = frame;
                ui.retain_state_keyed(|key| {
                    key.strip_prefix("feed::row-")
                        .and_then(|id| id.parse::<usize>().ok())
                        .is_none_or(|id| id >= first_shown)
                });
                assert_eq!(ui.keyed_state_count(), 20);
            });
        });
        report.push(("keyed state, never-repeating keys, retained", grew));
    }

    // Issue #510: screens with names that never repeat, each pushed and
    // popped once, release their hook segment and saved focus when the app
    // keeps only the screens on the stack.
    {
        let mut tb = TestBackend::new(100, 30);
        let mut screens = ScreenState::new("home");
        let grew = growth(|frame| {
            if frame % 2 == 0 {
                screens.push(format!("detail-{frame}"));
            } else {
                screens.pop();
            }
            let current = screens.current().to_string();
            tb.run_with_events(events_for(frame), |ui| {
                ui.screen("home", &mut screens, |ui| {
                    let opened = ui.use_state(|| 0u32);
                    *opened.get_mut(ui) += 1;
                    let _ = ui.button("open");
                });
                if current != "home" {
                    ui.screen(&current, &mut screens, |ui| {
                        let draft = ui.use_state(String::new);
                        draft.get_mut(ui).push('x');
                        let _ = ui.button("back");
                    });
                }
                let _ = ui.retain_screen_state(&mut screens, |_| false);
                assert!(ui.screen_state_count() <= 2);
            });
            assert!(screens.focus_state_count() <= 2);
        });
        report.push(("screens with unique names, retained", grew));
    }

    // Notifications and toasts expire; pushing one per frame must plateau.
    {
        let mut tb = TestBackend::new(100, 30);
        let mut toasts = ToastState::new();
        let grew = growth(|frame| {
            let tick = frame as u64;
            toasts.info(format!("toast {frame}"), tick);
            tb.render(|ui| {
                ui.notify(&format!("saved {frame}"), ToastLevel::Success);
                let _ = ui.toast(&mut toasts);
            });
        });
        report.push(("notify and toast every frame", grew));
    }

    // Issue #508: frame-clock toasts expire on the clock, here 16 ms a frame.
    {
        let mut tb = TestBackend::new(100, 30);
        let grew = growth(|frame| {
            tb.advance_time(Duration::from_millis(16)).unwrap();
            tb.render(|ui| {
                ui.notify_for(
                    &format!("copied {frame}"),
                    ToastLevel::Info,
                    Duration::from_secs(2),
                );
            });
        });
        report.push(("notify_for every frame", grew));
    }

    // Toasts pushed while their screen is not rendered still have to expire.
    {
        let mut toasts = ToastState::new();
        let grew = growth(|frame| {
            toasts.info(format!("background {frame}"), frame as u64);
        });
        report.push(("toasts pushed but never rendered", grew));
    }

    // Markdown and highlighted code that never repeat: parse and highlight
    // caches must evict.
    {
        let mut tb = TestBackend::new(100, 40);
        let grew = growth(|frame| {
            tb.render(|ui| {
                let _ = ui.markdown(&format!(
                    "# Title {frame}\n\nSome *text* `{frame}`\n\n- a\n- b {frame}\n\n```rust\nfn f{frame}() {{}}\n```\n"
                ));
                let code = format!("fn f{frame}() -> u32 {{ let x = {frame}; x + 1 }}\n");
                let _ = ui.code_block(&code).lang("rust").show();
            });
        });
        report.push(("unique markdown and code every frame", grew));
    }

    // A panic caught by an error boundary must leave nothing behind.
    {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let mut tb = TestBackend::new(100, 30);
        let grew = growth(|frame| {
            tb.render(|ui| {
                ui.error_boundary(|ui| {
                    ui.text("before");
                    assert!(frame % 2 != 0, "boom {frame}");
                });
                ui.text("after");
            });
        });
        std::panic::set_hook(previous);
        report.push(("error boundary panicking every other frame", grew));
    }

    // Overlays that open and close keep no per-open state.
    {
        let mut tb = TestBackend::new(100, 30);
        let grew = growth(|frame| {
            tb.run_with_events(events_for(frame), |ui| {
                ui.text("base");
                let _ = ui.button("ok");
                if frame % 3 != 0 {
                    let _ = ui.modal(|ui| {
                        ui.text(format!("modal {frame}"));
                        let _ = ui.button("close");
                    });
                }
            });
        });
        report.push(("modal opening and closing", grew));
    }

    // A log at its entry cap drops one entry for every entry pushed.
    {
        let mut tb = TestBackend::new(100, 30);
        let mut log = RichLogState::new();
        for line in 0..RichLogState::DEFAULT_MAX_ENTRIES {
            log.push_plain(format!("log line {line:06}"));
        }
        let grew = growth(|frame| {
            log.push_plain(format!("log line {frame:06}"));
            tb.run_with_events(events_for(frame), |ui| {
                let _ = ui.rich_log(&mut log);
            });
        });
        report.push(("rich log at its cap", grew));
    }

    // Streams that are replaced release everything the previous one cached.
    {
        let mut tb = TestBackend::new(100, 30);
        let mut text = StreamingTextState::new();
        let mut markdown = StreamingMarkdownState::new();
        let grew = growth(|frame| {
            if frame % 50 == 0 {
                text = StreamingTextState::new();
                markdown = StreamingMarkdownState::new();
            }
            text.push("tok ");
            markdown.push("**b** `c` ");
            tb.render(|ui| {
                let _ = ui.streaming_text(&mut text);
                let _ = ui.streaming_markdown(&mut markdown);
            });
        });
        report.push(("streams restarted every 50 frames", grew));
    }

    // Undo history is bounded, so edit-and-clear cycles settle.
    {
        let mut tb = TestBackend::new(100, 30);
        let mut input = TextInputState::new();
        let mut area = TextareaState::new();
        let grew = growth(|frame| {
            if frame % 48 == 0 {
                input.set_value("");
                area.set_value("");
            }
            let events = match frame % 4 {
                0 => EventBuilder::new().key('x').build(),
                1 => EventBuilder::new().paste("pasted words here").build(),
                2 => EventBuilder::new().key_code(KeyCode::Tab).build(),
                _ => EventBuilder::new().key_code(KeyCode::Backspace).build(),
            };
            tb.run_with_events(events, |ui| {
                let _ = ui.text_input(&mut input);
                let _ = ui.textarea(&mut area, 4);
            });
        });
        report.push(("text input and textarea edit cycles", grew));
    }

    // Collections whose data is replaced keep no caches for the old data.
    {
        let mut tb = TestBackend::new(100, 30);
        let mut list = ListState::new(Vec::<String>::new());
        let mut table = TableState::new(vec!["a", "b"], Vec::<Vec<String>>::new());
        let grew = growth(|frame| {
            if frame % 8 == 0 {
                let rows = 5 + frame % 40;
                list.set_items(
                    (0..rows)
                        .map(|row| format!("item {frame}-{row}"))
                        .collect::<Vec<_>>(),
                );
                table = TableState::new(
                    vec!["a", "b"],
                    (0..rows)
                        .map(|row| vec![format!("{frame}"), format!("{row}")])
                        .collect::<Vec<_>>(),
                );
            }
            tb.run_with_events(events_for(frame), |ui| {
                let _ = ui.list(&mut list);
                let _ = ui.table(&mut table);
            });
        });
        report.push(("list and table data replaced", grew));
    }

    // Scrollback output with a history limit keeps only that many lines.
    {
        let mut output = StaticOutput::new().with_history_limit(100);
        let grew = growth(|frame| {
            output.println(format!("build step {frame} finished"));
            let _ = output.drain_new();
        });
        report.push(("static output with a history limit", grew));
    }

    let leaking: Vec<String> = report
        .iter()
        .filter(|(_, grew)| *grew > SLACK_BYTES)
        .map(|(name, grew)| format!("{name}: +{grew} B over {HALF} frames"))
        .collect();
    assert!(
        leaking.is_empty(),
        "live heap kept growing after warm-up:\n  {}\nall scenarios: {report:?}",
        leaking.join("\n  ")
    );
}
