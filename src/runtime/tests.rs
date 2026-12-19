//! Issue #201 regression tests for the run-loop F12 / Shift+F12
//! keybinding handler. Exercises [`process_run_loop_event`] directly
//! so we don't need a real crossterm event source.
use super::*;

use std::io;
use std::time::Duration;

use crate::{Buffer, Event, KeyCode, Rect, event};

static PANIC_HOOK_TEST_GUARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(feature = "async")]
#[test]
fn zero_geometry_retained_events_do_not_schedule_immediate_frames() {
    assert!(!async_work_pending((0, 24), true, true));
    assert!(!async_work_pending((80, 0), true, true));
    assert!(async_work_pending((80, 24), true, false));
    assert!(async_work_pending((80, 24), false, true));
    assert!(!async_work_pending((80, 24), false, false));
    assert_eq!(
        async_wait_remaining(
            Duration::from_secs(1),
            Duration::ZERO,
            None,
            Duration::ZERO,
            false
        ),
        Duration::from_secs(1),
    );
    assert_eq!(
        async_wait_remaining(
            Duration::from_secs(1),
            Duration::ZERO,
            None,
            Duration::ZERO,
            true
        ),
        Duration::ZERO,
    );
}

fn key(modifiers: event::KeyModifiers) -> Event {
    Event::Key(event::KeyEvent {
        code: KeyCode::F(12),
        kind: event::KeyEventKind::Press,
        modifiers,
    })
}

fn char_key(ch: char, modifiers: event::KeyModifiers) -> Event {
    Event::Key(event::KeyEvent {
        code: KeyCode::Char(ch),
        kind: event::KeyEventKind::Press,
        modifiers,
    })
}

#[test]
fn terminal_text_sanitizer_replaces_control_bytes() {
    assert_eq!(
        sanitize_terminal_text("safe\x1b]52;c;AAAA\x07text\u{9b}tail"),
        "safe?]52;c;AAAA?text?tail"
    );
}

#[test]
fn fps_pacing_accounts_for_polling_and_rendering_together() {
    let remaining = fps_sleep_duration(Some(60), Duration::from_millis(16))
        .expect("a sub-frame remainder remains");
    assert!(remaining < Duration::from_millis(1));
    assert_eq!(
        fps_sleep_duration(Some(60), Duration::from_millis(20)),
        None,
        "a slow whole-loop iteration must not sleep again"
    );
    assert_eq!(fps_sleep_duration(None, Duration::ZERO), None);
}

#[test]
fn terminal_endpoint_validation_reports_each_non_tty_case() {
    assert!(validate_terminal_endpoints(true, true).is_ok());
    for endpoints in [(false, true), (true, false), (false, false)] {
        let err = validate_terminal_endpoints(endpoints.0, endpoints.1).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotConnected);
    }
}

#[test]
fn panic_hook_tracks_nested_session_ownership() {
    let _serial = PANIC_HOOK_TEST_GUARD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let outer = install_panic_hook();
    let inner = install_panic_hook();
    {
        let state = PANIC_HOOK_STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(state.active_sessions, 2);
        assert!(state.installed);
    }
    drop(inner);
    assert_eq!(
        PANIC_HOOK_STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active_sessions,
        1
    );
    drop(outer);
    let state = PANIC_HOOK_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(state.active_sessions, 0);
    assert!(!state.installed);
    assert!(state.previous.is_none());
    drop(state);

    let caught = std::panic::catch_unwind(|| {
        with_session_panic_hook(|| panic!("session panic"));
    });
    assert!(caught.is_err());
    let state = PANIC_HOOK_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(state.active_sessions, 0);
    assert!(!state.installed);
    assert!(state.previous.is_none());
}

#[test]
fn static_lines_are_sanitized_before_scrollback_write() {
    let lines = vec!["ok\x1b[31mred\x07".to_string()];
    let mut out = Vec::new();
    write_static_lines_to(&mut out, &lines).unwrap();
    assert_eq!(out, b"ok?[31mred?\r\n");
}

#[test]
fn quit_frame_keeps_final_static_log_available_for_drain() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 20, 2));
    let mut state = FrameState::default();
    let result = run_frame_kernel(
        &mut buffer,
        &mut state,
        &RunConfig::default(),
        (20, 2),
        Vec::new(),
        false,
        &mut |ui| {
            ui.static_log("final line");
            ui.quit();
        },
    );

    assert!(result.should_quit);
    assert_eq!(drain_static_log(&mut state), vec!["final line"]);
}

#[test]
fn ctrl_z_suspend_key_is_detected_separately_from_ctrl_c() {
    assert!(is_ctrl_z(&char_key('z', event::KeyModifiers::CONTROL)));
    assert!(!is_ctrl_z(&char_key('z', event::KeyModifiers::NONE)));
    assert!(is_ctrl_c(&char_key('c', event::KeyModifiers::CONTROL)));
    assert!(!is_ctrl_c(&char_key('z', event::KeyModifiers::CONTROL)));
}

#[test]
fn plain_f12_toggles_debug_mode() {
    let mut state = FrameState::default();
    let mut has_resize = false;
    assert!(!state.diagnostics.debug_mode);
    process_run_loop_event(&key(event::KeyModifiers::NONE), &mut state, &mut has_resize);
    assert!(state.diagnostics.debug_mode);
    process_run_loop_event(&key(event::KeyModifiers::NONE), &mut state, &mut has_resize);
    assert!(!state.diagnostics.debug_mode);
}

#[test]
fn shift_f12_cycles_debug_layer_without_toggling_overlay() {
    let mut state = FrameState::default();
    let mut has_resize = false;
    // Default layer is `All`; debug overlay starts off.
    assert_eq!(state.diagnostics.debug_layer, DebugLayer::All);
    assert!(!state.diagnostics.debug_mode);

    process_run_loop_event(
        &key(event::KeyModifiers::SHIFT),
        &mut state,
        &mut has_resize,
    );
    assert_eq!(state.diagnostics.debug_layer, DebugLayer::TopMost);
    // Cycling does not flip the on/off state.
    assert!(!state.diagnostics.debug_mode);

    process_run_loop_event(
        &key(event::KeyModifiers::SHIFT),
        &mut state,
        &mut has_resize,
    );
    assert_eq!(state.diagnostics.debug_layer, DebugLayer::BaseOnly);

    process_run_loop_event(
        &key(event::KeyModifiers::SHIFT),
        &mut state,
        &mut has_resize,
    );
    assert_eq!(state.diagnostics.debug_layer, DebugLayer::All);
}

#[test]
fn shift_f12_does_not_also_toggle_overlay() {
    // Regression for the modifier disambiguation: pre-fix, the F12
    // arm matched `..` modifiers so Shift+F12 would both cycle the
    // layer AND toggle the overlay on the same press.
    let mut state = FrameState::default();
    let mut has_resize = false;
    let before = state.diagnostics.debug_mode;
    process_run_loop_event(
        &key(event::KeyModifiers::SHIFT),
        &mut state,
        &mut has_resize,
    );
    assert_eq!(
        state.diagnostics.debug_mode, before,
        "Shift+F12 must not flip the on/off toggle"
    );
}

#[test]
fn plain_f12_does_not_cycle_layer() {
    // Symmetric guard: pressing plain F12 must not change the active
    // layer, only the on/off flag.
    let mut state = FrameState::default();
    let mut has_resize = false;
    let before = state.diagnostics.debug_layer;
    process_run_loop_event(&key(event::KeyModifiers::NONE), &mut state, &mut has_resize);
    assert_eq!(state.diagnostics.debug_layer, before);
}

#[cfg(feature = "async")]
#[test]
fn async_message_drain_reports_disconnect_after_sender_drop() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    tx.try_send(1u8).expect("channel has capacity");
    tx.try_send(2u8).expect("channel has capacity");
    drop(tx);

    let mut messages = Vec::new();
    let disconnected = drain_async_messages(&mut rx, &mut messages, 4);

    assert!(disconnected);
    assert_eq!(messages, vec![1, 2]);
}

#[cfg(feature = "async")]
#[test]
fn async_message_drain_respects_per_frame_budget_and_fifo_order() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    for message in 0u8..6 {
        tx.try_send(message).expect("channel has capacity");
    }

    let mut first = Vec::new();
    assert!(!drain_async_messages(&mut rx, &mut first, 2));
    assert_eq!(first, vec![0, 1]);

    let mut second = Vec::new();
    assert!(!drain_async_messages(&mut rx, &mut second, 3));
    assert_eq!(second, vec![2, 3, 4]);

    drop(tx);
    let mut final_batch = Vec::new();
    assert!(drain_async_messages(&mut rx, &mut final_batch, 3));
    assert_eq!(final_batch, vec![5]);
}

#[test]
fn async_message_budget_normalizes_zero_to_one() {
    assert_eq!(
        RunConfig::default()
            .async_message_budget(0)
            .async_message_budget,
        1
    );
}

#[cfg(feature = "async")]
fn test_async_handle(
    task: impl FnOnce(std::sync::Arc<std::sync::atomic::AtomicBool>) -> io::Result<()> + Send + 'static,
) -> AsyncRunHandle<()> {
    let (tx, _rx) = tokio::sync::mpsc::channel(1);
    let wake = std::sync::Arc::new(AsyncWake::default());
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let task_cancel = std::sync::Arc::clone(&cancel);
    let join = tokio::task::spawn_blocking(move || task(task_cancel));
    AsyncRunHandle {
        sender: Some(AsyncSender {
            inner: tx,
            wake: std::sync::Arc::clone(&wake),
        }),
        join: Some(join),
        cancel,
        wake,
        cancel_on_drop: true,
    }
}

#[cfg(feature = "async")]
#[tokio::test]
async fn async_run_handle_observes_normal_and_io_completion() {
    test_async_handle(|_| Ok(())).await.unwrap();

    let error = test_async_handle(|_| {
        Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "deterministic failure",
        ))
    })
    .await
    .unwrap_err();
    assert!(matches!(
        error,
        AsyncRunError::Io(ref err) if err.kind() == io::ErrorKind::BrokenPipe
    ));
}

#[cfg(feature = "async")]
#[tokio::test]
async fn async_run_handle_observes_panics_and_cancels_cooperatively() {
    let panic_error = test_async_handle(|_| panic!("render panic"))
        .await
        .unwrap_err();
    assert!(matches!(
        panic_error,
        AsyncRunError::Join(ref err) if err.is_panic()
    ));

    let handle = test_async_handle(|cancel| {
        while !cancel.load(std::sync::atomic::Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    });
    handle.cancel_and_join().await.unwrap();
}

#[cfg(feature = "async")]
#[tokio::test]
async fn async_sender_notifies_on_send_and_last_clone_drop() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(2);
    let wake = std::sync::Arc::new(AsyncWake::default());
    let sender = AsyncSender {
        inner: tx,
        wake: std::sync::Arc::clone(&wake),
    };

    let before_send = wake.generation();
    sender.send(7u8).await.unwrap();
    assert_ne!(wake.generation(), before_send);
    assert_eq!(rx.recv().await, Some(7));

    let clone = sender.clone();
    let before_drop = wake.generation();
    drop(clone);
    assert_ne!(wake.generation(), before_drop);
}

/// The render loop's wake check runs on a plain thread with no runtime
/// entered, so it must not need a time driver. A plain `#[test]` (no tokio
/// runtime at all) proves that: the old `block_on(timeout(ZERO, ..))` form
/// could not even be called here.
#[cfg(feature = "async")]
#[test]
fn wake_permit_check_needs_no_runtime_and_consumes_one_permit() {
    let notify = tokio::sync::Notify::new();
    assert!(!super::async_run::take_wake_permit(&notify));
    assert!(
        !super::async_run::take_wake_permit(&notify),
        "polling stores nothing"
    );

    notify.notify_one();
    assert!(super::async_run::take_wake_permit(&notify));
    assert!(
        !super::async_run::take_wake_permit(&notify),
        "one permit, one wake"
    );

    // Permits coalesce: many notifications before a check are one wake.
    notify.notify_one();
    notify.notify_one();
    assert!(super::async_run::take_wake_permit(&notify));
    assert!(!super::async_run::take_wake_permit(&notify));
}

// ── Issue #268: Ctrl+F12 devtools inspector toggle ───────────────────

#[test]
fn ctrl_f12_toggles_inspector_independently() {
    let mut state = FrameState::default();
    let mut has_resize = false;
    assert!(!state.diagnostics.inspector_mode);

    // Ctrl+F12 flips the inspector without touching debug overlay state.
    process_run_loop_event(
        &key(event::KeyModifiers::CONTROL),
        &mut state,
        &mut has_resize,
    );
    assert!(state.diagnostics.inspector_mode);
    assert!(
        !state.diagnostics.debug_mode,
        "Ctrl+F12 must not toggle the F12 outline overlay"
    );
    assert_eq!(
        state.diagnostics.debug_layer,
        DebugLayer::All,
        "Ctrl+F12 must not cycle the debug layer"
    );

    // A second Ctrl+F12 toggles it back off.
    process_run_loop_event(
        &key(event::KeyModifiers::CONTROL),
        &mut state,
        &mut has_resize,
    );
    assert!(!state.diagnostics.inspector_mode);
}

#[test]
fn plain_and_shift_f12_do_not_touch_inspector() {
    let mut state = FrameState::default();
    let mut has_resize = false;
    // Plain F12 (overlay toggle) leaves the inspector alone.
    process_run_loop_event(&key(event::KeyModifiers::NONE), &mut state, &mut has_resize);
    assert!(state.diagnostics.debug_mode);
    assert!(!state.diagnostics.inspector_mode);
    // Shift+F12 (layer cycle) also leaves the inspector alone.
    process_run_loop_event(
        &key(event::KeyModifiers::SHIFT),
        &mut state,
        &mut has_resize,
    );
    assert!(!state.diagnostics.inspector_mode);
}

// ── Issue #263: RunConfig::handle_suspend ────────────────────────────

#[test]
fn handle_suspend_defaults_to_true() {
    assert!(RunConfig::default().handle_suspend);
}

#[test]
fn handle_suspend_builder_opts_out() {
    let cfg = RunConfig::default().handle_suspend(false);
    assert!(!cfg.handle_suspend);
}

#[test]
fn handle_suspend_builder_is_independent_of_ctrl_c() {
    // Toggling suspend must not perturb the unrelated Ctrl+C toggle.
    let cfg = RunConfig::default()
        .handle_ctrl_c(false)
        .handle_suspend(false);
    assert!(!cfg.handle_ctrl_c);
    assert!(!cfg.handle_suspend);

    let cfg = RunConfig::default().handle_suspend(true);
    assert!(cfg.handle_suspend);
    assert!(cfg.handle_ctrl_c, "Ctrl+C default preserved");
}

// ── Resize debounce / coalesce ──────────────────────────────────────

fn resize(w: u32, h: u32) -> Event {
    Event::Resize(w, h)
}

#[test]
fn resize_batch_coalesces_to_single_invocation() {
    // Three resize events in one poll batch must collapse to exactly one
    // `on_resize` call (the helper that drives the single end-of-batch
    // call in `poll_events`). The final size is irrelevant to the count —
    // `handle_resize` re-reads `terminal::size()` — but we feed distinct
    // sizes to mirror a real drag burst.
    let batch = vec![resize(80, 24), resize(100, 30), resize(120, 40)];
    assert_eq!(
        resize_invocations_for_batch(&batch),
        1,
        "a burst of resizes must coalesce to one on_resize"
    );
}

#[test]
fn resize_batch_without_resize_invokes_zero_times() {
    // A batch with no resize event must not trigger `on_resize` at all.
    let batch = vec![key(event::KeyModifiers::NONE)];
    assert_eq!(resize_invocations_for_batch(&batch), 0);
    // Empty batch is likewise a no-op.
    assert_eq!(resize_invocations_for_batch(&[]), 0);
}

#[test]
fn resize_coalesce_uses_final_size_via_has_resize_flag() {
    // The single deferred `on_resize` is gated on `has_resize`, which
    // `process_run_loop_event` sets to `true` for any resize in the batch.
    // Feeding three resizes leaves the flag set once (idempotent), and the
    // coalescing helper agrees — this is exactly the `debug_assert_eq!`
    // invariant `poll_events` checks before its single `on_resize` call.
    let mut state = FrameState::default();
    let mut has_resize = false;
    let batch = vec![resize(80, 24), resize(100, 30), resize(120, 40)];
    for ev in &batch {
        process_run_loop_event(ev, &mut state, &mut has_resize);
    }
    assert!(has_resize, "any resize in the batch must set has_resize");
    assert_eq!(
        usize::from(has_resize),
        resize_invocations_for_batch(&batch)
    );
}

/// End-to-end test of the real signal-delivery wiring: install the
/// handler, deliver a real `SIGTSTP` through signal-hook's registry +
/// background thread, then drop the guard and confirm it closes the
/// registration and joins the thread without hanging or panicking.
///
/// While a run loop handles suspend, `SIGTSTP` neither stops the process nor
/// touches the terminal: the signal thread only records a request for the
/// run loop (#513), so raising it on the test process is safe here. The
/// suspend sequence itself is covered by the `write_suspend_sequence` unit
/// tests in `terminal` and the PTY test in `tests/pty_runtime.rs`.
#[cfg(unix)]
#[test]
fn suspend_handler_installs_delivers_and_tears_down() {
    // In constrained sandboxes signal registration can fail; if so the
    // wiring under test cannot be exercised, so skip rather than flake.
    let Ok(guard) = install_suspend_handler() else {
        return;
    };

    // While a run loop handles suspend, SIGTSTP must not take the default
    // stop: the run loop restores the terminal first.
    assert_eq!(super::suspend::default_stop_enabled(), Some(false));

    // A real SIGTSTP becomes a request for the run loop, nothing more.
    assert!(!take_suspend_request());
    let _ = signal_hook::low_level::raise(signal_hook::consts::SIGTSTP);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut requested = false;
    while !requested && std::time::Instant::now() < deadline {
        requested = take_suspend_request();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(requested, "SIGTSTP was not handed to the run loop");
    assert!(!take_suspend_request(), "one signal, one request");

    // A second, overlapping run loop keeps it that way until both are gone.
    let nested = install_suspend_handler();
    drop(guard);
    if nested.is_ok() {
        assert_eq!(super::suspend::default_stop_enabled(), Some(false));
    }

    // Dropping the guard closes the registration and joins the thread.
    // If `Handle::close` failed to wake `Signals::forever`, this hangs and
    // the test times out — a real regression signal.
    drop(nested);

    // With no run loop left, SIGTSTP stops the process again. signal-hook
    // keeps its process-level handler installed forever, so without this the
    // program could no longer be suspended after its first run loop ended.
    assert_eq!(super::suspend::default_stop_enabled(), Some(true));
}

// ── Mouse reporting mode (issue #444) ──────────────────────────────────

#[test]
fn mouse_bool_shim_maps_to_hover_and_off() {
    use crate::MouseMode;
    let on = RunConfig::default().mouse(true);
    assert_eq!(on.mouse_mode, Some(MouseMode::Hover));
    assert_eq!(on.effective_mouse_mode(), MouseMode::Hover);
    let off = RunConfig::default().mouse(false);
    assert_eq!(off.mouse_mode, Some(MouseMode::Off));
    assert_eq!(off.effective_mouse_mode(), MouseMode::Off);
    assert_eq!(MouseMode::from(true), MouseMode::Hover);
    assert_eq!(MouseMode::from(false), MouseMode::Off);
}

#[test]
fn remote_fallback_applies_only_to_the_default() {
    use super::config::resolve_mouse_mode;
    use crate::MouseMode;
    assert_eq!(
        RunConfig::default().mouse_mode,
        None,
        "automatic by default"
    );
    assert_eq!(resolve_mouse_mode(None, false), MouseMode::Drag);
    assert_eq!(resolve_mouse_mode(None, true), MouseMode::Click);
    for mode in [
        MouseMode::Off,
        MouseMode::Click,
        MouseMode::Drag,
        MouseMode::Hover,
    ] {
        assert_eq!(
            resolve_mouse_mode(Some(mode), true),
            mode,
            "never overridden"
        );
        assert_eq!(resolve_mouse_mode(Some(mode), false), mode);
    }
}

#[test]
fn inline_and_static_runs_default_to_mouse_off() {
    use crate::MouseMode;
    assert_eq!(
        RunConfig::default().effective_inline_mouse_mode(),
        MouseMode::Off
    );
    for mode in [MouseMode::Click, MouseMode::Drag, MouseMode::Hover] {
        assert_eq!(
            RunConfig::default()
                .mouse_mode(mode)
                .effective_inline_mouse_mode(),
            mode,
            "an explicit mode is honored inline too"
        );
    }
    assert_eq!(
        RunConfig::default()
            .mouse(true)
            .effective_inline_mouse_mode(),
        MouseMode::Hover
    );
}

#[test]
fn mouse_mode_filter_matches_the_reporting_level() {
    use crate::MouseMode;
    let moved = Event::mouse_move(1, 1);
    let drag = Event::mouse_drag(1, 1);
    let click = Event::mouse_click(1, 1);
    let key = Event::key_char('a');
    assert!(!MouseMode::Off.admits(&click) && MouseMode::Off.admits(&key));
    assert!(MouseMode::Click.admits(&click) && !MouseMode::Click.admits(&drag));
    assert!(!MouseMode::Click.admits(&moved));
    assert!(MouseMode::Drag.admits(&drag) && !MouseMode::Drag.admits(&moved));
    assert!(MouseMode::Hover.admits(&moved));
}

/// A previous panic hook that shows its own SLT session (a crash-report
/// screen) must be able to start and end it from inside the hook.
#[test]
fn previous_panic_hook_may_start_and_end_a_session() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    static STATE_LOCKED_IN_HOOK: AtomicBool = AtomicBool::new(false);
    static SESSIONS_FROM_HOOK: AtomicUsize = AtomicUsize::new(0);
    std::thread_local! {
        static PANICKING_SESSION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    let _serial = PANIC_HOOK_TEST_GUARD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let original = std::sync::Arc::new(std::panic::take_hook());
    let forward = std::sync::Arc::clone(&original);
    std::panic::set_hook(Box::new(move |info| {
        // Panics of unrelated tests pass straight through.
        if PANICKING_SESSION.with(std::cell::Cell::get) {
            // Probe first: starting a session with the state locked would
            // hang this thread instead of failing the test.
            if PANIC_HOOK_STATE.try_lock().is_ok() {
                drop(install_panic_hook());
                SESSIONS_FROM_HOOK.fetch_add(1, Ordering::SeqCst);
            } else {
                STATE_LOCKED_IN_HOOK.store(true, Ordering::SeqCst);
            }
        }
        forward(info);
    }));

    let caught = std::panic::catch_unwind(|| {
        PANICKING_SESSION.with(|flag| flag.set(true));
        with_session_panic_hook(|| panic!("session panic"));
    });
    PANICKING_SESSION.with(|flag| flag.set(false));
    drop(std::panic::take_hook());
    std::panic::set_hook(Box::new(move |info| original(info)));

    assert!(caught.is_err());
    assert!(
        !STATE_LOCKED_IN_HOOK.load(Ordering::SeqCst),
        "the previous hook must run without the panic hook state locked"
    );
    assert_eq!(SESSIONS_FROM_HOOK.load(Ordering::SeqCst), 1);
    let state = PANIC_HOOK_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(state.active_sessions, 0);
    assert!(!state.installed);
    assert!(state.previous.is_none());
}

/// The frame-rate cap is waited out by reading input, in whole milliseconds
/// so the poller's rounding cannot stretch the frame period.
#[test]
fn fps_cap_wait_reads_input_until_the_frame_deadline() {
    let ms = Duration::from_millis;
    for precise in [true, false] {
        assert_eq!(fps_cap_step(None, false, precise), FpsCapStep::Done);
        assert_eq!(fps_cap_step(None, true, precise), FpsCapStep::Done);
        // Less than the poller can time: sleep the rest, never poll(0) in a
        // loop.
        let rest = Duration::from_micros(670);
        assert_eq!(
            fps_cap_step(Some(rest), false, precise),
            FpsCapStep::Sleep(rest)
        );
        // A full batch is not grown; the unread input waits for the next
        // frame.
        assert_eq!(
            fps_cap_step(Some(ms(12)), true, precise),
            FpsCapStep::Sleep(ms(12))
        );
    }

    // A precise poller waits once, rounded down to whole milliseconds.
    assert_eq!(
        fps_cap_step(Some(Duration::from_micros(11_670)), false, true),
        FpsCapStep::Poll(ms(11))
    );
    assert_eq!(
        fps_cap_step(Some(ms(1)), false, true),
        FpsCapStep::Poll(ms(1))
    );
    assert_eq!(
        fps_cap_step(Some(Duration::from_micros(2_000_750)), false, true),
        FpsCapStep::Poll(ms(2_000))
    );
    // A coarse poller is never asked to wait: read, then sleep one slice.
    assert_eq!(
        fps_cap_step(Some(Duration::from_micros(11_670)), false, false),
        FpsCapStep::Drain(ms(1))
    );
    assert_eq!(
        fps_cap_step(Some(ms(1)), false, false),
        FpsCapStep::Drain(ms(1))
    );

    // Following the steps always ends, and never waits past the deadline.
    for (precise, expected_steps) in [(true, 3), (false, 18)] {
        let mut remaining = Duration::from_micros(16_667);
        let mut steps = 0;
        loop {
            steps += 1;
            let left = (!remaining.is_zero()).then_some(remaining);
            match fps_cap_step(left, false, precise) {
                FpsCapStep::Done => break,
                FpsCapStep::Poll(wait) | FpsCapStep::Drain(wait) => {
                    assert!(!wait.is_zero() && wait <= remaining);
                    remaining -= wait;
                }
                FpsCapStep::Sleep(rest) => {
                    assert_eq!(rest, remaining);
                    remaining = Duration::ZERO;
                }
            }
        }
        assert_eq!(steps, expected_steps, "precise poller: {precise}");
    }
}
