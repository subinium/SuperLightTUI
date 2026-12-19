//! Unit tests for the feedback widget family (confirm hit-testing, alert
//! argument order).

use crate::widgets::AlertLevel;
use crate::{EventBuilder, TestBackend};

// confirm() hit-test regression tests (issue #175)
// Layout: "ok? [Yes] [No]" at x=0
//   q_width=3, space=1 → yes_start=4, yes_end=9, no_start=10, no_end=14
//
// Clicks are hit-tested against the row's previous-frame rect, so each test
// renders the dialog once before clicking.

/// A backend that has already shown `ui.confirm("ok?", ..)` for one frame.
fn confirm_backend() -> TestBackend {
    let mut backend = TestBackend::new(40, 4);
    let mut answer = false;
    backend.render(|ui| {
        let _ = ui.confirm("ok?", &mut answer);
    });
    backend
}

/// On the frame a confirmation first appears there is no previous-frame rect
/// to hit-test. The row used to be assumed at x = 0 on any line, so the click
/// that opened the dialog could answer it.
#[test]
fn confirm_ignores_clicks_on_the_frame_it_first_appears() {
    for (x, y) in [(4, 0), (4, 3), (10, 2)] {
        let mut backend = TestBackend::new(40, 4);
        let mut answer = false;
        let mut clicked = true;
        backend.run_with_events(EventBuilder::new().click(x, y).build(), |ui| {
            clicked = ui.confirm("ok?", &mut answer).clicked;
        });
        assert!(
            !clicked,
            "click at ({x}, {y}) answered a dialog not yet shown"
        );
        assert!(!answer);
    }
}

/// Once shown, a click on another line still does not answer it.
#[test]
fn confirm_ignores_clicks_outside_its_row() {
    let mut backend = confirm_backend();
    let mut answer = false;
    let mut clicked = true;
    backend.run_with_events(EventBuilder::new().click(4, 2).build(), |ui| {
        clicked = ui.confirm("ok?", &mut answer).clicked;
    });
    assert!(!clicked);
    assert!(!answer);
}

#[test]
fn confirm_click_yes_registers_yes() {
    let mut backend = confirm_backend();
    let mut answer = false;
    let events = EventBuilder::new().click(4, 0).build(); // yes_start
    let mut clicked = false;
    backend.run_with_events(events, |ui| {
        let r = ui.confirm("ok?", &mut answer);
        clicked = r.clicked;
    });
    assert!(clicked, "click at yes_start should register");
    assert!(answer, "answer should be true");
}

#[test]
fn confirm_click_yes_right_boundary_does_not_hit_no() {
    let mut backend = confirm_backend();
    let mut answer = false;
    // yes_end=9, no_start=10: clicking at col 9 (between Yes and No) should not register
    let events = EventBuilder::new().click(9, 0).build();
    let mut clicked = false;
    backend.run_with_events(events, |ui| {
        let r = ui.confirm("ok?", &mut answer);
        clicked = r.clicked;
    });
    assert!(
        !clicked,
        "click between [Yes] and [No] (col 9) should not register"
    );
}

#[test]
fn confirm_click_no_registers_no() {
    let mut backend = confirm_backend();
    let mut answer = true;
    let events = EventBuilder::new().click(10, 0).build(); // no_start
    let mut clicked = false;
    backend.run_with_events(events, |ui| {
        let r = ui.confirm("ok?", &mut answer);
        clicked = r.clicked;
    });
    assert!(clicked, "click at no_start should register");
    assert!(!answer, "answer should be false");
}

#[test]
fn confirm_click_beyond_no_does_not_register() {
    let mut backend = confirm_backend();
    let mut answer = true;
    let events = EventBuilder::new().click(20, 0).build(); // well past no_end=14
    let mut clicked = false;
    backend.run_with_events(events, |ui| {
        let r = ui.confirm("ok?", &mut answer);
        clicked = r.clicked;
    });
    assert!(!clicked, "click past no_end should not register");
    // answer unchanged
    assert!(answer, "answer should remain unchanged");
}

#[test]
fn alert_message_first_then_level() {
    // Regression guard for the API-review-rules arg-order drift: `(message,
    // level)` is the shipped order. Compiles == doc order matches code.
    let mut tb = TestBackend::new(40, 5);
    tb.render(|ui| {
        let _ = ui.alert("Disk full", AlertLevel::Error);
    });
    tb.assert_contains("Disk full");
}
