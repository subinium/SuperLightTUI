//! Issue #511: an open `select` dropdown longer than its panel scrolls to keep
//! the cursor visible, and `MultiSelectState::max_visible` windows a long
//! `multi_select` around its cursor.

use slt::{Context, EventBuilder, KeyCode, MultiSelectState, SelectState, TestBackend};

fn keys(code: KeyCode, count: usize) -> Vec<slt::Event> {
    let mut events = EventBuilder::new();
    for _ in 0..count {
        events = events.key_code(code.clone());
    }
    events.build()
}

fn wheel(down: bool, x: u32, y: u32, count: usize) -> Vec<slt::Event> {
    let mut events = EventBuilder::new();
    for _ in 0..count {
        events = if down {
            events.scroll_down(x, y)
        } else {
            events.scroll_up(x, y)
        };
    }
    events.build()
}

// ── select ───────────────────────────────────────────────────────────

fn long_select() -> SelectState {
    SelectState::new((0..500).map(|i| format!("item {i}")).collect::<Vec<_>>())
}

/// The 60x12 screen is too short for the list, so the panel fills it: row 0
/// and row 11 are its borders and rows 1..=10 show ten items.
fn select_frame(ui: &mut Context, state: &mut SelectState) {
    ui.text("base");
    let _ = ui.row(|ui| {
        let _ = ui.select(state);
    });
    ui.text("below");
}

/// A 60x12 backend with the dropdown of `state` open and drawn.
fn open_select(state: &mut SelectState) -> TestBackend {
    let mut tb = TestBackend::new(60, 12);
    state.open = true;
    tb.render(|ui| select_frame(ui, state));
    tb.render(|ui| select_frame(ui, state));
    tb.assert_line_contains(1, "▸ item 0");
    tb
}

#[test]
fn select_keyboard_cursor_stays_on_screen() {
    let mut state = long_select();
    let mut tb = open_select(&mut state);

    // Past the last visible row the panel follows the cursor.
    tb.run_with_events(keys(KeyCode::Down, 30), |ui| select_frame(ui, &mut state));
    tb.assert_line_contains(10, "▸ item 30");
    tb.assert_line_contains(1, "item 21");
    tb.assert_not_contains("item 20 ");

    // Moving up inside the window does not scroll.
    tb.run_with_events(keys(KeyCode::Up, 9), |ui| select_frame(ui, &mut state));
    tb.assert_line_contains(1, "▸ item 21");
    tb.assert_line_contains(10, "item 30");

    // Above the first visible row it scrolls back.
    tb.run_with_events(keys(KeyCode::Up, 6), |ui| select_frame(ui, &mut state));
    tb.assert_line_contains(1, "▸ item 15");
    tb.assert_line_contains(10, "item 24");

    // Enter picks the item the cursor shows.
    tb.run_with_events(keys(KeyCode::Enter, 1), |ui| select_frame(ui, &mut state));
    assert_eq!(state.selected, 15);
    assert!(!state.open);
}

#[test]
fn select_cursor_reaches_the_last_item() {
    let mut state = long_select();
    let mut tb = open_select(&mut state);
    tb.run_with_events(keys(KeyCode::Down, 600), |ui| select_frame(ui, &mut state));
    tb.assert_line_contains(10, "▸ item 499");
    tb.assert_line_contains(1, "item 490");
}

#[test]
fn select_wheel_moves_the_cursor_and_the_view() {
    let mut state = long_select();
    let mut tb = open_select(&mut state);

    let mut app_saw_wheel = true;
    tb.run_with_events(wheel(true, 5, 5, 14), |ui| {
        select_frame(ui, &mut state);
        app_saw_wheel = ui.scroll_down();
    });
    tb.assert_line_contains(10, "▸ item 14");
    tb.assert_line_contains(1, "item 5");
    assert!(!app_saw_wheel, "the open list consumes the wheel over it");
    assert!(state.open);

    tb.run_with_events(wheel(false, 5, 5, 20), |ui| select_frame(ui, &mut state));
    tb.assert_line_contains(1, "▸ item 0");
}

#[test]
fn select_click_on_a_scrolled_row_picks_that_row() {
    let mut state = long_select();
    let mut tb = open_select(&mut state);
    tb.run_with_events(keys(KeyCode::Down, 30), |ui| select_frame(ui, &mut state));
    let (x, y) = tb.find_text("item 25").expect("item 25 is on screen");
    assert_eq!(y, 5);
    tb.run_with_events(EventBuilder::new().click(x, y).build(), |ui| {
        select_frame(ui, &mut state)
    });
    assert_eq!(state.selected, 25);
    assert!(!state.open);
}

#[test]
fn select_reopens_scrolled_to_a_far_selection() {
    let mut state = long_select();
    state.selected = 300;
    let mut tb = TestBackend::new(60, 12);
    tb.render(|ui| select_frame(ui, &mut state));
    tb.render(|ui| select_frame(ui, &mut state));
    tb.assert_contains("item 300");

    // Enter on the focused trigger opens the list at the selection.
    tb.run_with_events(keys(KeyCode::Enter, 1), |ui| select_frame(ui, &mut state));
    assert!(state.open);
    tb.render(|ui| select_frame(ui, &mut state));
    tb.assert_contains("▸ item 300");
}

#[test]
fn select_filter_resets_the_view_with_the_cursor() {
    let mut state = long_select();
    let mut tb = open_select(&mut state);
    tb.run_with_events(keys(KeyCode::Down, 200), |ui| select_frame(ui, &mut state));
    tb.assert_contains("▸ item 200");

    // Typing moves the cursor to the first match; the view follows it.
    tb.run_with_events(EventBuilder::new().key('4').key('9').build(), |ui| {
        select_frame(ui, &mut state)
    });
    tb.assert_contains("/49");
    tb.assert_contains("▸ item 49");

    // Clearing the query keeps the cursor on screen too.
    tb.run_with_events(keys(KeyCode::Esc, 1), |ui| select_frame(ui, &mut state));
    tb.assert_line_contains(1, "▸ item 0");
}

#[test]
fn short_select_draws_every_item_without_scrolling() {
    let mut state = SelectState::new(vec!["low", "medium", "high"]);
    let mut tb = TestBackend::new(30, 12);
    state.open = true;
    tb.render(|ui| select_frame(ui, &mut state));
    tb.render(|ui| select_frame(ui, &mut state));
    tb.run_with_events(keys(KeyCode::Down, 5), |ui| select_frame(ui, &mut state));
    tb.assert_contains("  low");
    tb.assert_contains("  medium");
    tb.assert_contains("▸ high");
}

// ── multi_select max_visible ─────────────────────────────────────────

fn options(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("opt {i:02}")).collect()
}

fn multi_frame(ui: &mut Context, state: &mut MultiSelectState) {
    ui.text("top");
    let _ = ui.multi_select(state);
    ui.text("bottom");
}

#[test]
fn multi_select_without_limit_draws_every_option() {
    let mut state = MultiSelectState::new(options(12));
    let mut tb = TestBackend::new(30, 20);
    tb.render(|ui| multi_frame(ui, &mut state));
    tb.assert_line_contains(1, "opt 00");
    tb.assert_line_contains(12, "opt 11");
    tb.assert_line_contains(13, "bottom");
    tb.assert_not_contains(" / 12");
}

#[test]
fn multi_select_limit_at_or_above_the_length_changes_nothing() {
    let mut plain = MultiSelectState::new(options(5));
    let mut limited = MultiSelectState::new(options(5)).max_visible(5);
    let mut a = TestBackend::new(30, 10);
    let mut b = TestBackend::new(30, 10);
    a.render(|ui| multi_frame(ui, &mut plain));
    b.render(|ui| multi_frame(ui, &mut limited));
    assert_eq!(a.to_string_trimmed(), b.to_string_trimmed());
}

#[test]
fn multi_select_window_follows_the_cursor() {
    let mut state = MultiSelectState::new(options(30)).max_visible(4);
    let mut tb = TestBackend::new(30, 10);
    tb.render(|ui| multi_frame(ui, &mut state));
    tb.assert_line_contains(1, "▸ [ ] opt 00");
    tb.assert_line_contains(4, "opt 03");
    tb.assert_line_contains(5, "1-4 / 30");
    tb.assert_line_contains(6, "bottom");

    tb.run_with_events(keys(KeyCode::Down, 6), |ui| multi_frame(ui, &mut state));
    assert_eq!(state.cursor, 6);
    tb.assert_line_contains(1, "opt 03");
    tb.assert_line_contains(4, "▸ [ ] opt 06");
    tb.assert_line_contains(5, "4-7 / 30");

    // Space toggles the option the cursor shows.
    tb.run_with_events(EventBuilder::new().key(' ').build(), |ui| {
        multi_frame(ui, &mut state)
    });
    assert!(state.selected.contains(&6));
    tb.assert_line_contains(4, "▸ [x] opt 06");

    tb.run_with_events(keys(KeyCode::Up, 5), |ui| multi_frame(ui, &mut state));
    tb.assert_line_contains(1, "▸ [ ] opt 01");
    tb.assert_line_contains(5, "2-5 / 30");
}

#[test]
fn multi_select_click_maps_through_the_window() {
    let mut state = MultiSelectState::new(options(30)).max_visible(4);
    let mut tb = TestBackend::new(30, 10);
    tb.render(|ui| multi_frame(ui, &mut state));
    tb.run_with_events(keys(KeyCode::Down, 10), |ui| multi_frame(ui, &mut state));
    tb.assert_line_contains(1, "opt 07");

    // Row 2 shows option 8.
    tb.run_with_events(EventBuilder::new().click(8, 2).build(), |ui| {
        multi_frame(ui, &mut state)
    });
    assert_eq!(state.selected_items(), ["opt 08"]);
    assert_eq!(state.cursor, 8);

    // The position line is not an option.
    tb.run_with_events(EventBuilder::new().click(2, 5).build(), |ui| {
        multi_frame(ui, &mut state)
    });
    assert_eq!(state.selected_items(), ["opt 08"]);
}

#[test]
fn multi_select_wheel_moves_the_cursor_only_when_windowed() {
    let mut state = MultiSelectState::new(options(30)).max_visible(4);
    let mut tb = TestBackend::new(30, 10);
    tb.render(|ui| multi_frame(ui, &mut state));
    let mut app_saw_wheel = true;
    tb.run_with_events(wheel(true, 4, 2, 9), |ui| {
        multi_frame(ui, &mut state);
        app_saw_wheel = ui.scroll_down();
    });
    assert_eq!(state.cursor, 9);
    assert!(!app_saw_wheel);
    tb.assert_line_contains(4, "▸ [ ] opt 09");
    tb.run_with_events(wheel(false, 4, 2, 2), |ui| multi_frame(ui, &mut state));
    assert_eq!(state.cursor, 7);

    // Without a limit the wheel is left to the app or an enclosing scrollable.
    let mut plain = MultiSelectState::new(options(5));
    let mut tb = TestBackend::new(30, 10);
    tb.render(|ui| multi_frame(ui, &mut plain));
    let mut app_saw_wheel = false;
    tb.run_with_events(wheel(true, 4, 2, 1), |ui| {
        multi_frame(ui, &mut plain);
        app_saw_wheel = ui.scroll_down();
    });
    assert_eq!(plain.cursor, 0);
    assert!(app_saw_wheel);
}

#[test]
fn multi_select_window_survives_shrinking_items() {
    let mut state = MultiSelectState::new(options(30)).max_visible(4);
    let mut tb = TestBackend::new(30, 10);
    tb.render(|ui| multi_frame(ui, &mut state));
    tb.run_with_events(keys(KeyCode::Down, 25), |ui| multi_frame(ui, &mut state));
    state.set_items(options(6));
    tb.render(|ui| multi_frame(ui, &mut state));
    assert_eq!(state.cursor, 5);
    tb.assert_line_contains(4, "▸ [ ] opt 05");
    tb.assert_line_contains(5, "3-6 / 6");

    state.set_items(options(3));
    tb.render(|ui| multi_frame(ui, &mut state));
    tb.assert_line_contains(1, "opt 00");
    tb.assert_line_contains(3, "▸ [ ] opt 02");
    tb.assert_line_contains(4, "bottom");
}
