//! Tests for the zero-dep frame-clock scheduler (issue #248).
//!
//! The scheduler reads one instant per frame, and `TestBackend::advance_time`
//! pins that instant, so every deadline here is hit exactly: no test sleeps
//! or depends on how long a frame takes. The basic fire / repeat / quiet
//! sequence lives in `tests/frame_clock_scheduler.rs`; this file covers
//! cancellation, window restarts, elapsed time, slot GC and overflow. The
//! pure interval arithmetic is proptested via
//! [`crate::widgets::intervals_elapsed`].

use crate::EventBuilder;
use crate::test_utils::TestBackend;
use std::time::Duration;

/// A backend whose frame clock is frozen, so time moves only through
/// [`advance`].
fn frozen_backend(width: u32, height: u32) -> TestBackend {
    let mut tb = TestBackend::new(width, height);
    tb.advance_time(Duration::ZERO).unwrap();
    tb
}

fn advance(tb: &mut TestBackend, ms: u64) {
    tb.advance_time(Duration::from_millis(ms)).unwrap();
}

#[test]
fn schedule_not_fired_before_deadline() {
    let mut tb = TestBackend::new(20, 3);
    let dur = Duration::from_secs(10); // far in the future

    let mut fired_any = false;
    for _ in 0..3 {
        tb.render(|ui| {
            if ui.schedule("t", dur) {
                fired_any = true;
            }
        });
    }
    assert!(!fired_any, "must never fire before the deadline elapses");
}

#[test]
fn cancel_rearms() {
    let mut tb = frozen_backend(20, 3);
    let dur = Duration::from_millis(15);
    let poll = |tb: &mut TestBackend| {
        let mut fired = false;
        tb.render(|ui| fired = ui.schedule("t", dur));
        fired
    };

    assert!(!poll(&mut tb), "must not fire on the arming frame");
    advance(&mut tb, 15);
    assert!(poll(&mut tb), "first arming should fire at its deadline");

    // Cancel, then re-arm in the same frame: a fresh slot whose deadline
    // counts from this frame, not from the original arming.
    tb.render(|ui| {
        ui.cancel("t");
        assert!(!ui.schedule("t", dur), "re-armed timer is not yet due");
    });
    advance(&mut tb, 14);
    assert!(
        !poll(&mut tb),
        "re-armed timer fired before its new deadline"
    );
    advance(&mut tb, 1);
    assert!(
        poll(&mut tb),
        "cancel then schedule must re-arm and fire again"
    );
    assert!(!poll(&mut tb), "one-shot must not fire a second time");
}

#[test]
fn debounce_typeahead() {
    let mut tb = frozen_backend(40, 3);
    let dur = Duration::from_millis(30);

    // Type "abc" 20 ms apart: each gap is inside the 30 ms window while the
    // burst as a whole outlasts it, so only a restart per keystroke keeps the
    // debounce quiet.
    for ch in ['a', 'b', 'c'] {
        let events = EventBuilder::new().key(ch).build();
        let mut fired = false;
        tb.run_with_events(events, |ui| {
            fired = ui.debounce("search", dur, /* dirty */ true);
        });
        assert!(!fired, "debounce must not fire while typing");
        advance(&mut tb, 20);
    }

    let poll = |tb: &mut TestBackend| {
        let mut fired = false;
        tb.render(|ui| {
            fired = ui.debounce("search", dur, false);
            if fired {
                ui.text("results");
            }
        });
        fired
    };

    // 20 ms after the last keystroke, 60 ms after the first.
    assert!(!poll(&mut tb), "window is measured from the last keystroke");
    advance(&mut tb, 10);
    assert!(poll(&mut tb), "debounce must fire once the window is quiet");
    tb.assert_contains("results");

    // Still quiet: no second firing until the input is dirtied again.
    advance(&mut tb, 100);
    assert!(!poll(&mut tb), "debounce fires only once per quiet window");
}

#[test]
fn exclusive_cancels_stale() {
    let mut tb = TestBackend::new(20, 3);

    // Frame 1: q1 claims the group.
    tb.render(|ui| {
        assert!(ui.exclusive("search", "q1"), "first claim wins");
    });

    // Frame 2: q2 supersedes; q1 is now stale.
    tb.render(|ui| {
        assert!(
            ui.exclusive("search", "q2"),
            "new claim supersedes and wins"
        );
        assert!(
            !ui.exclusive("search", "q1"),
            "superseded id must be cancelled"
        );
        // q2 re-polled is still the winner.
        assert!(ui.exclusive("search", "q2"), "current winner re-polls true");
    });

    // Frame 3: q1 stays retired permanently.
    tb.render(|ui| {
        assert!(!ui.exclusive("search", "q1"), "retired id never re-wins");
    });
}

#[test]
fn elapsed_reports_time_since_arming() {
    let mut tb = frozen_backend(20, 3);
    let mut elapsed = None;
    tb.render(|ui| {
        ui.schedule("t", Duration::from_secs(10));
        elapsed = ui.elapsed("t");
    });
    assert_eq!(elapsed, Some(Duration::ZERO));

    advance(&mut tb, 15);
    tb.render(|ui| {
        // Keep the slot alive this frame so it is not GC'd before we read it.
        ui.schedule("t", Duration::from_secs(10));
        elapsed = ui.elapsed("t");
    });
    assert_eq!(elapsed, Some(Duration::from_millis(15)));
}

#[test]
fn elapsed_unknown_for_missing_timer() {
    let mut tb = TestBackend::new(20, 3);
    let mut elapsed = Some(Duration::ZERO);
    tb.render(|ui| {
        elapsed = ui.elapsed("never-scheduled");
    });
    assert!(elapsed.is_none(), "unknown id should report None");
}

#[test]
fn gc_drops_untouched_slots() {
    let mut tb = TestBackend::new(20, 3);

    // Arm a timer.
    tb.render(|ui| {
        ui.schedule("t", Duration::from_secs(10));
    });
    assert_eq!(tb.scheduler_slot_count(), 1, "slot persists while sampled");

    // Render frames that never sample "t" -> the slot is GC'd.
    tb.render(|ui| {
        ui.text("nothing scheduled");
    });
    assert_eq!(
        tb.scheduler_slot_count(),
        0,
        "abandoned timer slot must be garbage-collected"
    );
}

#[test]
fn no_default_features_smoke() {
    // The scheduler must work with the default feature set and without async;
    // this is a plain compile+run smoke test of the public surface.
    let mut tb = TestBackend::new(20, 3);
    tb.render(|ui| {
        let _ = ui.schedule("a", Duration::from_millis(1));
        let _ = ui.every("b", Duration::from_millis(1));
        let _ = ui.debounce("c", Duration::from_millis(1), false);
        let _ = ui.exclusive("g", "x");
        ui.cancel("a");
        let _ = ui.elapsed("b");
    });
}

#[test]
fn huge_durations_do_not_overflow_instant_arithmetic() {
    let mut tb = TestBackend::new(20, 3);
    tb.render(|ui| {
        assert!(
            !ui.schedule("huge-once", Duration::MAX),
            "a huge one-shot timer should arm without firing immediately"
        );
        assert_eq!(
            ui.every("huge-every", Duration::MAX),
            0,
            "a huge interval should not fire on the arming frame"
        );
        assert!(
            !ui.debounce("huge-debounce", Duration::MAX, false),
            "a huge debounce window should arm without firing immediately"
        );
    });

    tb.render(|ui| {
        assert!(!ui.schedule("huge-once", Duration::MAX));
        assert_eq!(ui.every("huge-every", Duration::MAX), 0);
        assert!(!ui.debounce("huge-debounce", Duration::MAX, true));
    });
}

mod proptests {
    use super::*;
    use crate::widgets::intervals_elapsed;
    use proptest::prelude::*;

    proptest! {
        /// `every` never drops or double-counts intervals: summing the per-frame
        /// counts over an arbitrary sequence of frame gaps equals
        /// `floor(total_elapsed / interval)`.
        #[test]
        fn every_never_drops_or_double_counts(
            interval_us in 1u64..1_000_000u64,
            gaps_us in proptest::collection::vec(0u64..2_000_000u64, 0..40),
        ) {
            let interval = Duration::from_micros(interval_us);

            // Simulate the `every` advance loop deterministically, mirroring the
            // method: maintain `last`, accumulate `now` by each gap, fire
            // `intervals_elapsed(now - last, interval)`, advance `last`.
            let mut last = Duration::ZERO;
            let mut now = Duration::ZERO;
            let mut total_fired: u128 = 0;
            for g in &gaps_us {
                now += Duration::from_micros(*g);
                let fired = intervals_elapsed(now - last, interval);
                total_fired += fired as u128;
                last += interval * fired;
            }

            let expected = now.as_nanos() / interval.as_nanos();
            prop_assert_eq!(total_fired, expected);
        }

        /// `intervals_elapsed` is monotonic and matches integer division.
        #[test]
        fn intervals_elapsed_matches_floor_div(
            elapsed_ns in 0u64..u64::MAX,
            interval_ns in 1u64..u64::MAX,
        ) {
            let got = intervals_elapsed(
                Duration::from_nanos(elapsed_ns),
                Duration::from_nanos(interval_ns),
            );
            let expected = (elapsed_ns / interval_ns).min(u32::MAX as u64) as u32;
            prop_assert_eq!(got, expected);
        }
    }
}
