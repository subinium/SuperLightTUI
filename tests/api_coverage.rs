//! Public `Context` helpers that no other test calls.
//!
//! Each of these is small, but an untested public method is one that can
//! change meaning without anything noticing.

use slt::widgets::{ScreenState, ScrollState};
use slt::{DebugLayer, EventBuilder, KeyCode, MouseButton, TestBackend};

#[test]
fn mouse_drag_and_release_are_reported_per_button() {
    let mut tb = TestBackend::new(20, 5);
    let mut drag_left = None;
    let mut drag_right = Some((0, 0));
    let mut up_left = None;
    let mut up_right = Some((0, 0));
    tb.run_with_events(
        EventBuilder::new().drag(4, 2).mouse_up(7, 3).build(),
        |ui| {
            drag_left = ui.mouse_drag_button(MouseButton::Left);
            drag_right = ui.mouse_drag_button(MouseButton::Right);
            up_left = ui.mouse_up_button(MouseButton::Left);
            up_right = ui.mouse_up_button(MouseButton::Right);
        },
    );
    assert_eq!(drag_left, Some((4, 2)));
    assert_eq!(up_left, Some((7, 3)));
    assert_eq!(drag_right, None, "the drag was made with the left button");
    assert_eq!(up_right, None, "the release was of the left button");

    // A frame without mouse input reports neither.
    tb.render(|ui| {
        drag_left = ui.mouse_drag_button(MouseButton::Left);
        up_left = ui.mouse_up_button(MouseButton::Left);
    });
    assert_eq!((drag_left, up_left), (None, None));
}

#[test]
fn key_code_release_matches_releases_only() {
    let mut tb = TestBackend::new(20, 2);
    let mut released_x = false;
    let mut released_y = true;
    tb.run_with_events(EventBuilder::new().key_release('x').build(), |ui| {
        released_x = ui.key_code_release(KeyCode::Char('x'));
        released_y = ui.key_code_release(KeyCode::Char('y'));
    });
    assert!(released_x);
    assert!(!released_y);

    // A press of the same key is not a release.
    tb.run_with_events(EventBuilder::new().key('x').build(), |ui| {
        released_x = ui.key_code_release(KeyCode::Char('x'));
    });
    assert!(!released_x);
}

#[test]
fn set_debug_layer_persists_to_the_following_frames() {
    let mut tb = TestBackend::new(20, 2);
    let mut seen = Vec::new();
    tb.render(|ui| {
        seen.push(ui.debug_layer());
        ui.set_debug_layer(DebugLayer::BaseOnly);
        seen.push(ui.debug_layer());
    });
    tb.render(|ui| {
        seen.push(ui.debug_layer());
        ui.set_debug_layer(DebugLayer::TopMost);
    });
    tb.render(|ui| seen.push(ui.debug_layer()));
    assert_eq!(
        seen,
        [
            DebugLayer::default(),
            DebugLayer::BaseOnly,
            DebugLayer::BaseOnly,
            DebugLayer::TopMost,
        ]
    );
}

#[test]
fn scroll_col_fills_its_parent_and_scrolls_by_the_state_offset() {
    let mut tb = TestBackend::new(20, 4);
    let mut scroll = ScrollState::new();
    let frame = |tb: &mut TestBackend, scroll: &mut ScrollState| {
        tb.render(|ui| {
            let _ = ui.scroll_col(scroll, |ui| {
                for line in 0..30 {
                    ui.text(format!("Line {line}"));
                }
            });
        });
    };

    // The row count shows the column filled its parent: line 3 is drawn, and
    // it carries the "more below" marker in the last column.
    frame(&mut tb, &mut scroll);
    assert_eq!(tb.line(0), "Line 0");
    assert_eq!(tb.line(3), format!("{:<19}\u{25bc}", "Line 3"));
    // The state learns the content height from the frame before.
    frame(&mut tb, &mut scroll);
    assert!(scroll.can_scroll_down());

    scroll.scroll_down(10);
    frame(&mut tb, &mut scroll);
    assert!(tb.line(0).starts_with("Line 10"), "{:?}", tb.line(0));
    assert!(tb.line(3).starts_with("Line 13"), "{:?}", tb.line(3));
}

#[test]
fn retain_screen_state_drops_inactive_screens_that_are_not_kept() {
    let mut tb = TestBackend::new(30, 3);
    let mut screens = ScreenState::new("home");

    // Each screen counts its own visits in hook state isolated per screen.
    let visit = |tb: &mut TestBackend, screens: &mut ScreenState| -> u32 {
        let mut count = 0;
        tb.render(|ui| {
            for name in ["home", "detail-1", "detail-2"] {
                ui.screen(name, screens, |ui| {
                    let visits = ui.use_state(|| 0u32);
                    *visits.get_mut(ui) += 1;
                    count = *visits.get(ui);
                });
            }
        });
        count
    };

    screens.push("detail-1");
    assert_eq!(visit(&mut tb, &mut screens), 1);
    assert_eq!(visit(&mut tb, &mut screens), 2);
    screens.pop();
    screens.push("detail-2");
    assert_eq!(visit(&mut tb, &mut screens), 1);
    screens.pop();

    // Both detail screens are off the stack. Keep one, drop the other.
    let mut removed = 0;
    tb.render(|ui| {
        removed = ui.retain_screen_state(&mut screens, |name| name == "detail-1");
    });
    assert_eq!(removed, 1, "only detail-2 is dropped");

    screens.push("detail-1");
    assert_eq!(visit(&mut tb, &mut screens), 3, "kept state continues");
    screens.pop();
    screens.push("detail-2");
    assert_eq!(visit(&mut tb, &mut screens), 1, "dropped state starts over");

    // A screen that is on the stack is never dropped, whatever `keep` says.
    tb.render(|ui| {
        removed = ui.retain_screen_state(&mut screens, |_| false);
    });
    assert_eq!(visit(&mut tb, &mut screens), 2, "detail-2 is still active");
    assert!(removed >= 1, "the inactive detail-1 was dropped: {removed}");
}
