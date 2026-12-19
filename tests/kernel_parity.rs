//! Frame-kernel parity: `frame()` with a custom backend must produce the
//! same buffers as `TestBackend` for previous-frame hit testing. Parity for
//! stateful hooks across arbitrary event sequences is covered by
//! `tests/kernel_proptest.rs`.

mod support;

use slt::widgets::TabsState;
use slt::{AppState, Context, EventBuilder, TestBackend};

use support::{RecordingBackend, render_with_frame_backend};

fn render_tabs(ui: &mut Context, state: &mut TabsState) {
    let _ = ui.tabs(state);
    if let Some(label) = state.selected_label() {
        ui.text(format!("active={label}"));
    }
}

#[test]
fn frame_backend_matches_test_backend_for_prev_frame_hit_testing() {
    let mut headless = TestBackend::new(40, 4);
    let mut backend = RecordingBackend::new(40, 4);
    let mut app_state = AppState::new();
    let mut headless_tabs = TabsState::new(vec!["One", "Two", "Three"]);
    let mut backend_tabs = TabsState::new(vec!["One", "Two", "Three"]);

    headless.render(|ui| render_tabs(ui, &mut headless_tabs));
    let mut first_render = |ui: &mut Context| render_tabs(ui, &mut backend_tabs);
    let backend_output =
        render_with_frame_backend(&mut backend, &mut app_state, &[], &mut first_render)
            .expect("initial backend frame should render");
    assert_eq!(headless.to_string_trimmed(), backend_output);
    assert_eq!(headless_tabs.selected, backend_tabs.selected);

    let click_second_tab = EventBuilder::new().click(10, 0).build();
    headless.render_with_events(click_second_tab.clone(), 0, 1, |ui| {
        render_tabs(ui, &mut headless_tabs)
    });
    let mut second_render = |ui: &mut Context| render_tabs(ui, &mut backend_tabs);
    let backend_output = render_with_frame_backend(
        &mut backend,
        &mut app_state,
        &click_second_tab,
        &mut second_render,
    )
    .expect("click backend frame should render");

    assert_eq!(headless.to_string_trimmed(), backend_output);
    assert_eq!(headless_tabs.selected, 1);
    assert_eq!(headless_tabs.selected, backend_tabs.selected);
}
