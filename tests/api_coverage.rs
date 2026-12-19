//! Public API that no other test calls, or that only the crate itself calls
//! (#515): small `Context` helpers, event constructors and the `*_colored`
//! widget variants.
//!
//! Each of these is small, but an untested public method is one that can
//! change meaning without anything noticing.

use slt::widgets::{ListState, PaginatorState, ScreenState, ScrollState, TableState};
use slt::{
    Bar, BarChartConfig, BarDirection, BarGroup, Color, ColorPickerState, Context, DebugLayer,
    Event, EventBuilder, KeyCode, KeyEventKind, MouseButton, RadioState, SelectState, TabsState,
    TestBackend, TextInputState, WidgetColors,
};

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

#[test]
fn key_code_release_matches_non_character_keys() {
    // Both public constructors build the same release event.
    let built = EventBuilder::new().key_code_release(KeyCode::Enter).build();
    assert_eq!(built, vec![Event::key_code_release(KeyCode::Enter)]);
    let key = built[0].as_key().expect("a key event");
    assert_eq!(key.code, KeyCode::Enter);
    assert_eq!(key.kind, KeyEventKind::Release);

    let mut tb = TestBackend::new(20, 2);
    let (mut enter_released, mut esc_released, mut enter_pressed) = (false, true, true);
    tb.run_with_events(built, |ui| {
        enter_released = ui.key_code_release(KeyCode::Enter);
        esc_released = ui.key_code_release(KeyCode::Esc);
        enter_pressed = ui.key_code(KeyCode::Enter);
    });
    assert!(enter_released);
    assert!(!esc_released, "only Enter was released");
    assert!(!enter_pressed, "a release is not a press");

    // A press of the same key is not a release.
    tb.run_with_events(EventBuilder::new().key_code(KeyCode::Enter).build(), |ui| {
        enter_released = ui.key_code_release(KeyCode::Enter);
    });
    assert!(!enter_released);
}

#[test]
fn is_group_focused_follows_focus_into_and_out_of_the_group() {
    let mut tb = TestBackend::new(30, 6);
    let mut input = TextInputState::new();
    let mut form_focused = Vec::new();
    let mut other_focused = false;
    let mut app = |ui: &mut Context| {
        let _ = ui.group("form").col(|ui| {
            let _ = ui.text_input(&mut input);
        });
        let _ = ui.button("Outside");
        form_focused.push(ui.is_group_focused("form"));
        other_focused |= ui.is_group_focused("other");
    };
    let tab = || EventBuilder::new().key_code(KeyCode::Tab).build();

    // Groups are known from the previous frame, so the first frame reports
    // none; then the input inside "form" holds the initial focus.
    tb.render(&mut app);
    tb.render(&mut app);
    // Tab moves focus to the button outside the group, then back around.
    tb.run_with_events(tab(), &mut app);
    tb.render(&mut app);
    tb.run_with_events(tab(), &mut app);
    tb.render(&mut app);
    drop(app);

    let settled: Vec<bool> = [0, 1, 3, 5].iter().map(|&i| form_focused[i]).collect();
    assert_eq!(settled, [false, true, false, true], "{form_focused:?}");
    assert!(!other_focused, "no group named \"other\" exists");
}

#[test]
fn bar_chart_grouped_with_applies_its_configuration() {
    let groups = [
        BarGroup::new("2023", vec![Bar::new("Rev", 100.0), Bar::new("Cost", 50.0)]),
        BarGroup::new("2024", vec![Bar::new("Rev", 80.0), Bar::new("Cost", 20.0)]),
    ];
    let draw = |max_size: u32, configure: fn(&mut BarChartConfig)| -> String {
        let mut tb = TestBackend::new(40, 30);
        tb.render(|ui| {
            let _ = ui.bar_chart_grouped_with(&groups, configure, max_size);
        });
        tb.to_string_trimmed()
    };
    let rev_bar_lengths = |frame: &str| -> Vec<usize> {
        frame
            .lines()
            .filter(|line| line.contains("Rev"))
            .map(|line| line.matches('\u{2588}').count())
            .collect()
    };
    let rows_between_groups = |frame: &str| {
        let row = |label| frame.lines().position(|line| line == label).unwrap();
        row("2024") - row("2023")
    };

    // An empty configuration draws exactly what `bar_chart_grouped` draws.
    let default = draw(20, |_| {});
    let mut plain = TestBackend::new(40, 30);
    plain.render(|ui| {
        let _ = ui.bar_chart_grouped(&groups, 20);
    });
    assert_eq!(default, plain.to_string_trimmed());
    assert_eq!(
        rev_bar_lengths(&default),
        [20, 16],
        "scaled to the largest bar"
    );

    let scaled = draw(20, |config| {
        config.max_value(200.0);
    });
    assert_eq!(
        rev_bar_lengths(&scaled),
        [10, 8],
        "scaled to max_value:\n{scaled}"
    );

    let packed = draw(20, |config| {
        config.group_gap(0);
    });
    assert_eq!(rows_between_groups(&default), 5, "{default}");
    assert_eq!(rows_between_groups(&packed), 3, "no gap rows:\n{packed}");

    // Vertical bars stand side by side with their labels on one row below.
    let vertical = draw(8, |config| {
        config.direction(BarDirection::Vertical);
    });
    let label_rows = |frame: &str| frame.lines().filter(|line| *line == "Rev Cost").count();
    assert_eq!(label_rows(&default), 0);
    assert_eq!(label_rows(&vertical), 2, "{vertical}");
}

/// Every foreground and background color painted in the frame.
fn painted_colors(tb: &TestBackend) -> Vec<Color> {
    let mut colors = Vec::new();
    for y in 0..tb.height() {
        for x in 0..tb.width() {
            let style = tb.buffer().get(x, y).style;
            colors.extend(style.fg);
            colors.extend(style.bg);
        }
    }
    colors
}

/// Every `*_colored` widget variant paints the color it was given. Most of
/// them are otherwise only reached through their plain form, which passes
/// `WidgetColors::new()`, so an override that stopped reaching the frame
/// would go unnoticed (#515).
#[test]
#[allow(deprecated)] // the single-`Color` variants are deprecated, but still public
fn colored_widget_variants_paint_the_given_color() {
    // Which override a widget paints depends on its state (a focused button
    // paints `accent`, its label otherwise `fg`), so every field carries the
    // same mark; no theme paints this color.
    const MARK: Color = Color::Rgb(1, 2, 3);
    let colors = WidgetColors::new()
        .fg(MARK)
        .bg(MARK)
        .border(MARK)
        .accent(MARK);
    type Draw = fn(&mut Context, &WidgetColors);
    let cases: [(&str, Draw); 19] = [
        ("tabs_colored", |ui, c| {
            let _ = ui.tabs_colored(&mut TabsState::new(vec!["One", "Two"]), c);
        }),
        ("checkbox_colored", |ui, c| {
            let _ = ui.checkbox_colored("Agree", &mut false, c);
        }),
        ("toggle_colored", |ui, c| {
            let _ = ui.toggle_colored("Wifi", &mut true, c);
        }),
        ("select_colored", |ui, c| {
            let _ = ui.select_colored(&mut SelectState::new(vec!["One", "Two"]), c);
        }),
        ("radio_colored", |ui, c| {
            let _ = ui.radio_colored(&mut RadioState::new(vec!["One", "Two"]), c);
        }),
        ("color_picker_colored", |ui, c| {
            let mut state = ColorPickerState::new(vec![Color::Red, Color::Blue]);
            let _ = ui.color_picker_colored(&mut state, c);
        }),
        ("list_colored", |ui, c| {
            let _ = ui.list_colored(&mut ListState::new(vec!["One", "Two"]), c);
        }),
        ("list_reorderable_colored", |ui, c| {
            let _ = ui.list_reorderable_colored(&mut ListState::new(vec!["One", "Two"]), c);
        }),
        ("table_colored", |ui, c| {
            let mut state = TableState::new(vec!["Name"], vec![vec!["a"], vec!["b"]]);
            let _ = ui.table_colored(&mut state, c);
        }),
        ("paginator_colored", |ui, c| {
            let _ = ui.paginator_colored(&mut PaginatorState::new(50, 10), c);
        }),
        ("text_input_colored", |ui, c| {
            let mut state = TextInputState::new();
            state.value = "typed".into();
            let _ = ui.text_input_colored(&mut state, c);
        }),
        ("button_colored", |ui, c| {
            let _ = ui.button_colored("Save", c);
        }),
        ("badge_colored", |ui, c| {
            ui.badge_colored("NEW", c.fg.unwrap());
        }),
        ("stat_colored", |ui, c| {
            ui.stat_colored("CPU", "72%", c.fg.unwrap());
        }),
        ("separator_colored", |ui, c| {
            ui.separator_colored(c.fg.unwrap());
        }),
        ("progress_bar_colored", |ui, c| {
            ui.progress_bar_colored(0.4, 30, c.fg.unwrap());
        }),
        ("help_colored", |ui, c| {
            ui.help_colored(&[("q", "quit")], c.fg.unwrap(), c.fg.unwrap());
        }),
        ("line_chart_colored", |ui, c| {
            ui.line_chart_colored(&[1.0, 3.0, 2.0, 5.0], 20, 4, c.fg.unwrap());
        }),
        ("area_chart_colored", |ui, c| {
            ui.area_chart_colored(&[1.0, 3.0, 2.0, 5.0], 20, 4, c.fg.unwrap());
        }),
    ];
    for (name, draw) in cases {
        let mut tb = TestBackend::new(60, 12);
        tb.render(|ui| draw(ui, &colors));
        assert!(
            painted_colors(&tb).contains(&MARK),
            "{name} did not paint the color it was given:\n{tb}"
        );
    }
}
