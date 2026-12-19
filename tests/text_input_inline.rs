//! `TextInputState::inline`: a `text_input` drawn as one borderless row
//! (0.27.1). Layout next to a prefix, scrolling, wide graphemes, selection,
//! mouse mapping and the single-line key ownership that keeps Enter, Up and
//! Down available to the app.

use slt::{Context, EventBuilder, KeyCode, KeyModifiers, TestBackend, TextInputState};

/// `> ` prompt followed by the inline input, then a line below it.
fn prompt(ui: &mut Context, input: &mut TextInputState) -> slt::Response {
    let mut response = slt::Response::none();
    let _ = ui.row(|ui| {
        ui.text("> ");
        response = ui.text_input(input);
    });
    ui.text("below");
    response
}

fn render_twice(tb: &mut TestBackend, mut f: impl FnMut(&mut Context)) {
    tb.render(&mut f);
    tb.render(&mut f);
}

#[test]
fn inline_input_is_one_borderless_row_next_to_a_prefix() {
    let mut tb = TestBackend::new(30, 4);
    let mut input = TextInputState::with_placeholder("search").inline(true);
    let mut rect = slt::Rect::default();
    render_twice(&mut tb, |ui| rect = prompt(ui, &mut input).rect);
    tb.assert_line(0, "> ▎search");
    tb.assert_line(1, "below");
    tb.assert_not_contains("╭");
    // The row fills the rest of the line after the prefix.
    assert_eq!((rect.x, rect.y, rect.width, rect.height), (2, 0, 28, 1));

    let mut events = EventBuilder::new();
    for ch in "héllo".chars() {
        events = events.key(ch);
    }
    tb.run_with_events(events.build(), |ui| {
        prompt(ui, &mut input);
    });
    tb.assert_line(0, "> héllo▎");
    tb.assert_line(1, "below");
}

#[test]
fn unfocused_inline_input_shows_the_placeholder_without_a_caret() {
    let mut tb = TestBackend::new(30, 4);
    let mut first = TextInputState::with_placeholder("first").inline(true);
    let mut second = TextInputState::with_placeholder("second").inline(true);
    render_twice(&mut tb, |ui| {
        let _ = ui.text_input(&mut first);
        let _ = ui.text_input(&mut second);
    });
    tb.assert_line(0, "▎first");
    tb.assert_line(1, "second");
}

#[test]
fn inline_input_in_a_column_does_not_take_free_height() {
    let mut tb = TestBackend::new(20, 8);
    let mut input = TextInputState::new().inline(true);
    input.set_value("query");
    render_twice(&mut tb, |ui| {
        let _ = ui.container().h(8).col(|ui| {
            let _ = ui.text_input(&mut input);
            let _ = ui.container().grow(1).col(|ui| {
                ui.text("fills");
            });
            ui.text("footer");
        });
    });
    tb.assert_line(0, "query▎");
    tb.assert_line(1, "fills");
    tb.assert_line(7, "footer");
}

#[test]
fn long_value_scrolls_to_keep_the_cursor_in_view() {
    let mut tb = TestBackend::new(12, 3);
    let mut input = TextInputState::new().inline(true);
    input.set_value("abcdefghijklmnopqrstuvwxyz");
    render_twice(&mut tb, |ui| {
        prompt(ui, &mut input);
    });
    // 10 cells after the prefix: the last nine letters and the caret.
    tb.assert_line(0, "> rstuvwxyz▎");
    tb.assert_line(1, "below");

    tb.run_with_events(EventBuilder::new().key_code(KeyCode::Home).build(), |ui| {
        prompt(ui, &mut input);
    });
    tb.assert_line(0, "> ▎abcdefghi");
}

#[test]
fn trailing_sibling_keeps_its_place_beside_a_long_value() {
    let mut tb = TestBackend::new(20, 2);
    let mut input = TextInputState::new().inline(true);
    input.set_value("a long query that does not fit");
    let frame = |ui: &mut Context, input: &mut TextInputState| {
        let _ = ui.row(|ui| {
            ui.text("> ");
            let _ = ui.text_input(input);
            ui.text("[3]");
        });
    };
    render_twice(&mut tb, |ui| frame(ui, &mut input));
    // 20 cells: "> ", 15 for the input (14 letters and the caret), "[3]".
    tb.assert_line(0, "> t does not fit▎[3]");
}

#[test]
fn wide_graphemes_scroll_without_splitting_a_cluster() {
    let mut tb = TestBackend::new(12, 2);
    let mut input = TextInputState::new().inline(true);
    input.set_value("漢字漢字漢字漢字");
    render_twice(&mut tb, |ui| {
        prompt(ui, &mut input);
    });
    // Column 7 cuts the fourth glyph: its visible half becomes one space.
    tb.assert_line(0, ">  漢字漢字▎");
}

#[test]
fn selection_and_mouse_map_to_the_borderless_text() {
    let mut tb = TestBackend::new(30, 3);
    let mut input = TextInputState::new().inline(true);
    input.set_value("hello world");
    render_twice(&mut tb, |ui| {
        prompt(ui, &mut input);
    });
    // The prefix takes two cells and the row has no border or padding, so
    // cell 2 + i is grapheme i.
    tb.run_with_events(EventBuilder::new().click(4, 0).build(), |ui| {
        prompt(ui, &mut input);
    });
    assert_eq!(input.cursor, 2);
    assert_eq!(input.selection(), None);

    tb.run_with_events(
        EventBuilder::new()
            .key_with(KeyCode::End, KeyModifiers::SHIFT)
            .build(),
        |ui| {
            prompt(ui, &mut input);
        },
    );
    assert_eq!(input.selected_text(), Some("llo world"));
    let buffer = tb.buffer();
    let plain = buffer.get(2, 0).style;
    let selected = buffer.get(4, 0).style;
    assert_ne!(plain, selected, "selected text is highlighted");
}

#[test]
fn enter_up_and_down_reach_the_app_while_the_inline_input_is_focused() {
    let mut tb = TestBackend::new(30, 4);
    let mut input = TextInputState::new().inline(true);
    render_twice(&mut tb, |ui| {
        prompt(ui, &mut input);
    });

    let events = EventBuilder::new()
        .key('q')
        .key_code(KeyCode::Up)
        .key_code(KeyCode::Down)
        .key_code(KeyCode::Enter)
        .build();
    let mut before = (false, false, false, false);
    let mut after = (false, false);
    let mut response = slt::Response::none();
    tb.run_with_events(events, |ui| {
        before = (
            ui.key('q'),
            ui.key_code(KeyCode::Up),
            ui.key_code(KeyCode::Down),
            ui.key_code(KeyCode::Enter),
        );
        response = prompt(ui, &mut input);
        after = (ui.key_code(KeyCode::Up), ui.key_code(KeyCode::Down));
    });
    assert!(response.focused);
    // The printable key belongs to the input, whatever the call order.
    assert!(!before.0);
    assert_eq!(input.value, "q");
    // Up, Down and Enter are not withheld by text-entry ownership ...
    assert!(before.1 && before.2 && before.3);
    // ... the input leaves Up / Down unconsumed ...
    assert_eq!(after, (true, true));
    // ... and reports Enter as a submit.
    assert!(response.submitted);
}

#[test]
fn validation_messages_stack_below_an_inline_row_in_a_row_parent() {
    let mut tb = TestBackend::new(30, 4);
    let mut input = TextInputState::new().inline(true);
    input.set_value("x");
    input.validate_now(|_| Err("too short".into()));
    render_twice(&mut tb, |ui| {
        prompt(ui, &mut input);
    });
    tb.assert_line(0, "> x▎");
    tb.assert_line(1, "  ⚠ too short");
    tb.assert_line(2, "below");
}
