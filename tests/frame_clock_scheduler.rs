//! Frame clock and scheduler: tick advancement, deterministic clocks,
//! hover / focus retention across custom frames, hit-area invalidation on
//! resize, debug key toggles, and FPS measurement including backend flush.

use slt::{
    AppState, Backend, Buffer, Context, Event, EventBuilder, Rect, RunConfig, TestBackend,
    ToastLevel, Tween,
};
use std::io;
use std::time::Duration;

struct Sink {
    buffer: Buffer,
    delay: Duration,
}

impl Sink {
    fn new(width: u32, height: u32) -> Self {
        Self {
            buffer: Buffer::empty(Rect::new(0, 0, width, height)),
            delay: Duration::ZERO,
        }
    }

    fn render(&mut self, state: &mut AppState, events: &[Event], mut f: impl FnMut(&mut Context)) {
        self.buffer.reset();
        assert!(slt::frame(self, state, &RunConfig::default(), events, &mut f).unwrap());
    }
}

impl Backend for Sink {
    fn size(&self) -> (u32, u32) {
        (self.buffer.area.width, self.buffer.area.height)
    }
    fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.buffer
    }
    fn flush(&mut self) -> io::Result<()> {
        std::thread::sleep(self.delay);
        Ok(())
    }
}

#[test]
fn test_backend_advances_ticks_like_frame() {
    let mut backend = TestBackend::new(20, 3);
    let mut seen = Vec::new();
    for _ in 0..3 {
        backend.render(|ui| seen.push(ui.tick()));
    }
    assert_eq!(seen, [0, 1, 2]);
    backend
        .sequence()
        .tick(|ui| assert_eq!(ui.tick(), 3))
        .tick(|ui| assert_eq!(ui.tick(), 4))
        .run();
}

#[test]
fn deterministic_clock_drives_scheduler_without_sleeping() {
    let mut backend = TestBackend::new(20, 3);
    backend.advance_time(Duration::ZERO).unwrap();
    backend.render(|ui| {
        assert!(!ui.schedule("once", Duration::from_millis(10)));
        assert_eq!(ui.every("repeat", Duration::from_millis(5)), 0);
        assert!(!ui.debounce("quiet", Duration::from_millis(10), true));
    });
    backend.advance_time(Duration::from_millis(12)).unwrap();
    backend.render(|ui| {
        assert!(ui.schedule("once", Duration::from_millis(10)));
        assert_eq!(ui.every("repeat", Duration::from_millis(5)), 2);
        assert!(ui.debounce("quiet", Duration::from_millis(10), false));
    });
    backend.render(|ui| {
        assert!(!ui.schedule("once", Duration::from_millis(10)));
        assert_eq!(ui.every("repeat", Duration::from_millis(5)), 0);
        assert!(!ui.debounce("quiet", Duration::from_millis(10), false));
    });
}

#[test]
fn custom_frame_retains_hover_and_reduces_focus_loss_in_order() {
    let mut sink = Sink::new(20, 3);
    let mut state = AppState::new();
    sink.render(&mut state, &EventBuilder::new().click(2, 1).build(), |ui| {
        assert_eq!(ui.mouse_pos(), Some((2, 1)));
    });
    sink.render(&mut state, &[], |ui| {
        assert_eq!(ui.mouse_pos(), Some((2, 1)))
    });
    sink.render(
        &mut state,
        &EventBuilder::new().click(2, 1).focus_lost().build(),
        |ui| {
            assert_eq!(ui.mouse_pos(), None);
        },
    );
    sink.render(
        &mut state,
        &EventBuilder::new().focus_lost().click(3, 1).build(),
        |ui| {
            assert_eq!(ui.mouse_pos(), Some((3, 1)));
        },
    );
}

#[test]
fn custom_frame_invalidates_old_hit_areas_on_explicit_or_implicit_resize() {
    for explicit in [false, true] {
        let mut sink = Sink::new(80, 4);
        let mut state = AppState::new();
        sink.render(&mut state, &[], |ui| {
            let _ = ui.row(|ui| {
                ui.spacer();
                let _ = ui.button("go");
            });
        });
        let old_x = (0..80)
            .find(|&x| sink.buffer.get(x, 0).symbol == "g")
            .unwrap();
        sink.buffer.resize(Rect::new(0, 0, 120, 4));
        let events = if explicit {
            EventBuilder::new().resize(120, 4).click(old_x, 0).build()
        } else {
            EventBuilder::new().click(old_x, 0).build()
        };
        sink.render(&mut state, &events, |ui| {
            let _ = ui.row(|ui| {
                ui.spacer();
                assert!(!ui.button("go").clicked);
            });
        });
        let new_x = (0..120)
            .find(|&x| sink.buffer.get(x, 0).symbol == "g")
            .unwrap();
        assert_ne!(old_x, new_x);
        sink.render(
            &mut state,
            &EventBuilder::new().click(new_x, 0).build(),
            |ui| {
                let _ = ui.row(|ui| {
                    ui.spacer();
                    assert!(ui.button("go").clicked);
                });
            },
        );
    }
}

#[test]
fn custom_frame_debug_keys_toggle_once() {
    let mut sink = Sink::new(20, 3);
    let mut state = AppState::new();
    sink.render(
        &mut state,
        &EventBuilder::new().key_code(slt::KeyCode::F(12)).build(),
        |ui| {
            assert!(ui.debug_enabled());
        },
    );
    sink.render(&mut state, &[], |ui| assert!(ui.debug_enabled()));
    sink.render(
        &mut state,
        &EventBuilder::new().key_code(slt::KeyCode::F(12)).build(),
        |ui| {
            assert!(!ui.debug_enabled());
        },
    );
}

#[test]
fn fps_measures_frame_cadence_including_backend_flush() {
    let mut sink = Sink::new(20, 3);
    sink.delay = Duration::from_millis(30);
    let mut state = AppState::new();
    for _ in 0..3 {
        sink.render(&mut state, &[], |ui| {
            ui.text("frame");
        });
    }
    assert!(
        state.fps_f64() > 0.0 && state.fps_f64() < 100.0,
        "fps={}",
        state.fps_f64()
    );
    assert!(state.flush_duration() >= Duration::from_millis(25));
    assert!(state.frame_interval() >= Duration::from_millis(25));
}

/// Issue #508: the frame clock behind `Context::time` starts at zero on the
/// first frame and moves only with the (here injected) clock, not with the
/// number of frames.
#[test]
fn time_counts_from_the_first_frame_on_the_frame_clock() {
    let mut backend = TestBackend::new(20, 3);
    backend.advance_time(Duration::ZERO).unwrap();
    let mut seen = Vec::new();
    for _ in 0..3 {
        backend.render(|ui| seen.push(ui.time()));
    }
    backend.advance_time(Duration::from_millis(250)).unwrap();
    backend.render(|ui| seen.push(ui.time()));
    assert_eq!(
        seen,
        [
            Duration::ZERO,
            Duration::ZERO,
            Duration::ZERO,
            Duration::from_millis(250)
        ]
    );
}

/// Issue #508 acceptance: a `Duration` tween and a `notify_for` toast end
/// after the same wall-clock time at a 16 ms and at a 100 ms tick rate,
/// while a tick-count tween takes six times longer at the slower rate.
#[test]
fn duration_forms_take_the_same_time_at_any_tick_rate() {
    const LENGTH: Duration = Duration::from_millis(600);
    let mut counted_ends = Vec::new();
    for step in [Duration::from_millis(16), Duration::from_millis(100)] {
        let mut backend = TestBackend::new(40, 6);
        backend.advance_time(Duration::ZERO).unwrap();
        let mut timed = Tween::over(0.0, 1.0, LENGTH);
        let mut counted = Tween::new(0.0, 1.0, 36);
        backend.render(|ui| {
            timed.reset_at(ui.time());
            counted.reset(ui.tick());
            ui.notify_for("saved", ToastLevel::Success, LENGTH);
        });
        backend.assert_contains("saved");

        let (mut tween_end, mut toast_end, mut counted_end) = (None, None, None);
        while tween_end.is_none() || toast_end.is_none() || counted_end.is_none() {
            backend.advance_time(step).unwrap();
            let mut now = Duration::ZERO;
            backend.render(|ui| {
                now = ui.time();
                let _ = timed.value_at(now);
                let _ = counted.value(ui.tick());
            });
            if timed.is_done() {
                tween_end.get_or_insert(now);
            }
            if counted.is_done() {
                counted_end.get_or_insert(now);
            }
            if !backend.to_string_trimmed().contains("saved") {
                toast_end.get_or_insert(now);
            }
            assert!(
                now < Duration::from_secs(10),
                "never ended at {step:?} per frame"
            );
        }
        // Both end on the first frame at or after 600 ms.
        for end in [tween_end.unwrap(), toast_end.unwrap()] {
            assert!(
                end >= LENGTH && end < LENGTH + step,
                "ended at {end:?} with {step:?} per frame"
            );
        }
        counted_ends.push(counted_end.unwrap());
    }
    // 36 frames: 576 ms at 16 ms per frame, 3.6 s at 100 ms.
    assert_eq!(
        counted_ends,
        [Duration::from_millis(576), Duration::from_millis(3_600)]
    );
}

/// `notify_for` and `notify` toasts share the overlay; each expires on its
/// own clock.
#[test]
fn notify_for_and_notify_expire_independently() {
    let mut backend = TestBackend::new(40, 6);
    backend.advance_time(Duration::ZERO).unwrap();
    backend.render(|ui| {
        ui.notify("counted", ToastLevel::Info);
        ui.notify_for("timed", ToastLevel::Warning, Duration::from_secs(1));
    });
    backend.assert_contains("counted");
    backend.assert_contains("timed");
    // A second passes in one frame: only the timed toast is gone.
    backend.advance_time(Duration::from_secs(1)).unwrap();
    backend.render(|_| {});
    backend.assert_contains("counted");
    backend.assert_not_contains("timed");
    // 180 frames later the counted toast is gone too, with no time passing.
    for _ in 0..179 {
        backend.render(|_| {});
    }
    backend.assert_not_contains("counted");
}
