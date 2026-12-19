//! Unit tests for the commanding family: the command palette keeps its
//! selected row on screen (#511) and the frame-clock chord timeout (#508).

use std::time::Duration;

use crate::widgets::{CommandPaletteState, PaletteCommand};
use crate::{Context, EventBuilder, KeyCode, TestBackend};

/// An open palette of `count` commands named `cmd 0`, `cmd 1`, ...
fn palette(count: usize) -> CommandPaletteState {
    let mut state = CommandPaletteState::new(
        (0..count)
            .map(|i| PaletteCommand::new(format!("cmd {i}"), format!("about {i}")))
            .collect(),
    );
    state.open = true;
    state
}

fn frame(state: &mut CommandPaletteState) -> impl FnMut(&mut Context) + '_ {
    |ui| {
        let _ = ui.command_palette(state);
    }
}

/// Whether `cmd {n}` is on screen as the selected row (and not, say,
/// `cmd {n}0`).
fn shows_selected(tb: &TestBackend, n: usize) -> bool {
    let label = format!("▸ cmd {n}");
    (0..tb.height()).any(|y| {
        let line = tb.line(y);
        line.find(&label)
            .is_some_and(|at| !line[at + label.len()..].starts_with(|c: char| c.is_ascii_digit()))
    })
}

/// How many command rows are on screen (rows start with the two-cell
/// selection marker or its blank; the query box has neither).
fn command_rows(tb: &TestBackend) -> usize {
    (0..tb.height())
        .filter(|&y| {
            let line = tb.line(y);
            line.contains("  cmd ") || line.contains("▸ cmd ")
        })
        .count()
}

/// The column of the palette's left border, which must not move while the
/// list scrolls.
fn left_border(tb: &TestBackend) -> u32 {
    let (x, _) = tb.find_text("╭").expect("palette border");
    x
}

#[test]
fn keyboard_selection_stays_visible_down_and_back_up() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(60);
    tb.render(frame(&mut state));
    let border = left_border(&tb);
    for n in 1..60 {
        tb.run_with_events(
            EventBuilder::new().key_code(KeyCode::Down).build(),
            frame(&mut state),
        );
        assert!(
            shows_selected(&tb, n),
            "row {n} scrolled out of view:\n{}",
            tb.to_string_trimmed()
        );
        assert_eq!(command_rows(&tb), 4, "a full window at row {n}");
        assert_eq!(left_border(&tb), border, "the palette moved at row {n}");
    }
    // Back to the top: the window follows the selection up.
    for n in (0..59).rev() {
        tb.run_with_events(
            EventBuilder::new().key_code(KeyCode::Up).build(),
            frame(&mut state),
        );
        assert!(
            shows_selected(&tb, n),
            "row {n} scrolled out of view:\n{}",
            tb.to_string_trimmed()
        );
        assert_eq!(command_rows(&tb), 4, "a full window at row {n}");
    }
}

#[test]
fn window_shows_only_the_rows_that_fit() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(60);
    tb.render(frame(&mut state));
    // 12 rows: panel border and padding (4), query box (3), selected row's
    // description (1) leave four command rows.
    tb.assert_contains("▸ cmd 0");
    tb.assert_contains("cmd 3");
    tb.assert_not_contains("cmd 4");
    let events = (0..10)
        .flat_map(|_| EventBuilder::new().key_code(KeyCode::Down).build())
        .collect();
    tb.run_with_events(events, frame(&mut state));
    for row in 7..=9 {
        tb.assert_contains(&format!("cmd {row}"));
    }
    tb.assert_contains("▸ cmd 10");
    tb.assert_contains("about 10");
    tb.assert_not_contains("cmd 6");
    tb.assert_not_contains("cmd 11");
}

#[test]
fn wheel_over_the_list_moves_the_selection_into_view() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(60);
    tb.render(frame(&mut state));
    let (x, y) = tb.find_text("cmd 1").expect("second row");
    for _ in 0..20 {
        tb.run_with_events(
            EventBuilder::new().scroll_down(x, y).build(),
            frame(&mut state),
        );
    }
    assert_eq!(state.selected(), 20);
    tb.assert_contains("▸ cmd 20");
    for _ in 0..5 {
        tb.run_with_events(
            EventBuilder::new().scroll_up(x, y).build(),
            frame(&mut state),
        );
    }
    assert_eq!(state.selected(), 15);
    tb.assert_contains("▸ cmd 15");
    assert!(state.open, "the wheel does not run a command");
    assert_eq!(state.last_selected, None);
}

#[test]
fn click_runs_the_command_under_the_pointer_after_scrolling() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(60);
    tb.render(frame(&mut state));
    let events = (0..30)
        .flat_map(|_| EventBuilder::new().key_code(KeyCode::Down).build())
        .collect();
    tb.run_with_events(events, frame(&mut state));
    tb.assert_contains("▸ cmd 30");

    // A row above the selection.
    let (x, y) = tb.find_text("cmd 28").expect("row 28 shown");
    let mut changed = false;
    tb.run_with_events(EventBuilder::new().click(x, y).build(), |ui| {
        changed = ui.command_palette(&mut state).changed;
    });
    assert!(changed);
    assert_eq!(state.last_selected, Some(28));
    assert!(!state.open);
}

#[test]
fn click_on_the_description_line_runs_the_selected_command() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(60);
    tb.render(frame(&mut state));
    tb.run_with_events(
        EventBuilder::new().key_code(KeyCode::Down).build(),
        frame(&mut state),
    );
    let (x, y) = tb.find_text("about 1").expect("description of row 1");
    tb.run_with_events(EventBuilder::new().click(x, y).build(), frame(&mut state));
    assert_eq!(state.last_selected, Some(1));

    // The row below the description is the next command, not row 1 again.
    state.toggle();
    tb.render(frame(&mut state));
    let (x, y) = tb.find_text("cmd 1").expect("row 1");
    let (_, description) = tb.find_text("about 0").expect("description of row 0");
    assert_eq!(y, description + 1);
    tb.run_with_events(EventBuilder::new().click(x, y).build(), frame(&mut state));
    assert_eq!(state.last_selected, Some(1));
}

#[test]
fn pointer_is_ignored_on_the_frame_the_palette_opens() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(10);
    tb.render(frame(&mut state));
    let (x, y) = tb.find_text("cmd 2").expect("row 2");
    state.open = false;
    tb.render(frame(&mut state));
    // Reopened: the rows of two frames ago are not what the pointer saw.
    state.open = true;
    tb.run_with_events(EventBuilder::new().click(x, y).build(), frame(&mut state));
    assert!(state.open);
    assert_eq!(state.last_selected, None);
}

#[test]
fn typing_resets_the_window_to_the_best_match() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(60);
    tb.render(frame(&mut state));
    let events = (0..40)
        .flat_map(|_| EventBuilder::new().key_code(KeyCode::Down).build())
        .collect();
    tb.run_with_events(events, frame(&mut state));
    tb.assert_contains("▸ cmd 40");
    tb.run_with_events(EventBuilder::new().key('5').build(), frame(&mut state));
    assert_eq!(state.selected(), 0);
    assert_eq!(state.scroll_offset(), 0);
    tb.assert_contains("▸ cmd 5");
}

#[test]
fn shrinking_matches_keep_the_window_full() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = palette(60);
    tb.render(frame(&mut state));
    let events = (0..59)
        .flat_map(|_| EventBuilder::new().key_code(KeyCode::Down).build())
        .collect();
    tb.run_with_events(events, frame(&mut state));
    tb.assert_contains("▸ cmd 59");
    for row in 56..=58 {
        tb.assert_contains(&format!("cmd {row}"));
    }
    // The app narrows the query itself, leaving fewer matches than the old
    // scroll offset: the window moves up instead of showing blank rows.
    state.input = "cmd 1".to_string();
    tb.render(frame(&mut state));
    assert_eq!(command_rows(&tb), 4, "{}", tb.to_string_trimmed());
    assert!(state.scroll_offset() + 4 <= state.filtered_indices_cached().len());

    // A replaced, shorter list starts at its top.
    state.input.clear();
    state.set_commands(
        (0..3)
            .map(|i| PaletteCommand::new(format!("new {i}"), ""))
            .collect(),
    );
    tb.render(frame(&mut state));
    for row in 0..3 {
        tb.assert_contains(&format!("new {row}"));
    }
}

#[test]
fn key_chord_within_times_out_on_the_frame_clock() {
    // The same 400 ms pause between the keys at two tick rates: the
    // frame-clock timeout lets it through at both.
    for (step, frames) in [
        (Duration::from_millis(16), 25),
        (Duration::from_millis(100), 4),
    ] {
        let mut tb = TestBackend::new(20, 2);
        tb.advance_time(Duration::ZERO).unwrap();
        let mut fired = false;
        tb.run_with_events(EventBuilder::new().key('g').build(), |ui| {
            fired |= ui.key_chord_within("gg", Duration::from_millis(500));
        });
        for _ in 0..frames {
            tb.advance_time(step).unwrap();
            tb.render(|ui| {
                fired |= ui.key_chord_within("gg", Duration::from_millis(500));
            });
        }
        tb.run_with_events(EventBuilder::new().key('g').build(), |ui| {
            fired |= ui.key_chord_within("gg", Duration::from_millis(500));
        });
        assert!(fired, "a 400 ms pause at {step:?} per frame");
    }

    // A 600 ms pause is too long, at either rate.
    for (step, frames) in [
        (Duration::from_millis(16), 38),
        (Duration::from_millis(100), 6),
    ] {
        let mut tb = TestBackend::new(20, 2);
        tb.advance_time(Duration::ZERO).unwrap();
        let mut fired = false;
        tb.run_with_events(EventBuilder::new().key('g').build(), |ui| {
            fired |= ui.key_chord_within("gg", Duration::from_millis(500));
        });
        for _ in 0..frames {
            tb.advance_time(step).unwrap();
            tb.render(|_| {});
        }
        tb.run_with_events(EventBuilder::new().key('g').build(), |ui| {
            fired |= ui.key_chord_within("gg", Duration::from_millis(500));
        });
        assert!(!fired, "a 600 ms pause at {step:?} per frame");
    }
}

#[test]
fn panel_keeps_its_width_while_a_wider_row_scrolls_in() {
    let mut tb = TestBackend::new(80, 12);
    let mut state = CommandPaletteState::new(
        (0..30)
            .map(|i| {
                let label = if i == 20 {
                    "w".repeat(100)
                } else {
                    format!("cmd {i}")
                };
                PaletteCommand::new(label, format!("about {i}"))
            })
            .collect(),
    );
    state.open = true;
    let width = |tb: &TestBackend| {
        let (left, y) = tb.find_text("╭").expect("palette border");
        let right = tb.line(y).trim_end().chars().count() as u32;
        (left, right - left)
    };
    tb.render(frame(&mut state));
    // The 100-cell label is scrolled out of view, yet it already sizes the
    // panel, up to the palette's 60-cell maximum.
    tb.assert_not_contains("www");
    let before = width(&tb);
    assert_eq!(before.1, 60);
    let events = (0..20)
        .flat_map(|_| EventBuilder::new().key_code(KeyCode::Down).build())
        .collect();
    tb.run_with_events(events, frame(&mut state));
    tb.assert_contains("▸ wwww");
    assert_eq!(width(&tb), before);
}
