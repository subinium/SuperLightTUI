//! Regression tests for the selection, commanding and layout widget families:
//! grid column alignment, screen navigation identity, large select / palette
//! lists, gutter highlights, and public state fields set out of range.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use slt::widgets::PickerMode;
use slt::{
    Color, ColorPickerState, CommandPaletteState, Context, EventBuilder, GridColumn, GutterOpts,
    HighlightRange, KeyCode, MultiSelectState, PaletteCommand, ScreenState, ScrollState,
    SelectState, TestBackend, TextInputState,
};

// ── allocation counting ──────────────────────────────────────────────

struct CountingAllocator;

thread_local! {
    /// `Some(count)` while this thread measures. Const-initialised, so the
    /// allocator can read it without allocating. Per thread, so tests running
    /// in parallel never see each other's allocations.
    static ALLOCATIONS: Cell<Option<usize>> = const { Cell::new(None) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // `try_with` fails only during thread teardown, when nothing measures.
        let _ = ALLOCATIONS.try_with(|count| {
            if let Some(n) = count.get() {
                count.set(Some(n + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

fn count_allocations(f: impl FnOnce()) -> usize {
    ALLOCATIONS.with(|count| count.set(Some(0)));
    f();
    ALLOCATIONS.with(|count| count.replace(None)).unwrap_or(0)
}

// ── helpers ──────────────────────────────────────────────────────────

fn column_of(tb: &TestBackend, text: &str) -> u32 {
    tb.find_text(text)
        .unwrap_or_else(|| panic!("{text:?} is not on screen:\n{tb}"))
        .0
}

/// Compare the whole frame, printing the actual frame as paste-ready lines.
fn assert_frame(tb: &TestBackend, expected: &[&str]) {
    let actual = tb.to_string_trimmed();
    let actual: Vec<&str> = actual.lines().collect();
    if actual != expected {
        let mut listing = String::new();
        for line in &actual {
            listing.push_str(&format!("        {line:?},\n"));
        }
        panic!("frame differs; actual frame:\n{listing}");
    }
}

fn downs(count: usize) -> Vec<slt::Event> {
    let mut events = EventBuilder::new();
    for _ in 0..count {
        events = events.key_code(KeyCode::Down);
    }
    events.build()
}

// ── grid ─────────────────────────────────────────────────────────────

#[test]
fn grid_short_last_row_lines_up_with_the_rows_above() {
    let mut tb = TestBackend::new(30, 4);
    tb.render(|ui| {
        let _ = ui.grid(3, |ui| {
            for label in ["a0", "b0", "c0", "a1", "b1"] {
                ui.text(label);
            }
        });
    });
    assert_eq!(column_of(&tb, "a1"), column_of(&tb, "a0"));
    assert_eq!(column_of(&tb, "b1"), column_of(&tb, "b0"));
}

#[test]
fn grid_columns_short_last_row_keeps_the_column_widths() {
    let mut tb = TestBackend::new(30, 4);
    tb.render(|ui| {
        let columns = [
            GridColumn::Grow(1),
            GridColumn::Grow(2),
            GridColumn::Fixed(6),
        ];
        let _ = ui.grid_columns(&columns, |ui| {
            for label in ["a0", "b0", "c0", "a1", "b1"] {
                ui.text(label);
            }
        });
    });
    assert_eq!(column_of(&tb, "b0"), 8);
    assert_eq!(column_of(&tb, "c0"), 24);
    assert_eq!(column_of(&tb, "b1"), column_of(&tb, "b0"));
}

#[test]
fn grid_with_fewer_children_than_columns_keeps_equal_cells() {
    let mut tb = TestBackend::new(40, 2);
    tb.render(|ui| {
        let _ = ui.grid(4, |ui| {
            ui.text("first");
            ui.text("second");
        });
    });
    assert_eq!(column_of(&tb, "first"), 0);
    assert_eq!(column_of(&tb, "second"), 10);
}

/// Render `count` one-letter children through `grid` and check that every
/// child shares its x position with the child at the top of its column.
fn assert_grid_columns_line_up(
    width: u32,
    cols: usize,
    count: usize,
    grid: impl FnOnce(&mut Context, &dyn Fn(&mut Context)),
) {
    let labels: Vec<String> = ('a'..='z').take(count).map(String::from).collect();
    let mut tb = TestBackend::new(width, 8);
    tb.render(|ui| {
        grid(ui, &|ui: &mut Context| {
            for label in &labels {
                ui.text(label.as_str());
            }
        });
    });
    for (index, label) in labels.iter().enumerate() {
        // A cell squeezed to zero width shows nothing to compare.
        let (Some(cell), Some(top)) = (tb.find_text(label), tb.find_text(&labels[index % cols]))
        else {
            continue;
        };
        assert_eq!(
            cell.0, top.0,
            "{label:?} left its column (width {width}, {cols} columns, {count} children):\n{tb}"
        );
        assert_eq!(
            cell.1 as usize,
            index / cols,
            "{label:?} is on the wrong row:\n{tb}"
        );
    }
}

#[test]
fn grid_rows_line_up_for_every_width_and_child_count() {
    for width in 1..=48 {
        for cols in 1..=6_usize {
            for count in 1..=(2 * cols + 1) {
                assert_grid_columns_line_up(width, cols, count, |ui, children| {
                    let _ = ui.grid(cols as u32, children);
                });
            }
        }
        let columns = [
            GridColumn::Fixed(3),
            GridColumn::Grow(2),
            GridColumn::Percent(20),
            GridColumn::Auto,
        ];
        for count in 1..=9 {
            assert_grid_columns_line_up(width, columns.len(), count, |ui, children| {
                let _ = ui.grid_columns(&columns, children);
            });
        }
    }
}

#[test]
fn grid_columns_tolerates_degenerate_column_specs() {
    let mut tb = TestBackend::new(40, 4);
    tb.render(|ui| {
        let columns = [
            GridColumn::Percent(255),
            GridColumn::Grow(0),
            GridColumn::Fixed(0),
            GridColumn::Fixed(u32::MAX),
            GridColumn::Grow(u16::MAX),
        ];
        let _ = ui.grid_columns(&columns, |ui| {
            for label in ["a", "b", "c", "d", "e", "f"] {
                ui.text(label);
            }
        });
        let _ = ui.grid_columns(&[], |ui| {
            ui.text("solo");
        });
    });
    tb.assert_contains("a");
    tb.assert_contains("solo");
}

#[test]
fn grid_cells_in_a_padded_row_stay_interactive() {
    let mut tb = TestBackend::new(30, 4);
    let mut clicked = Vec::new();
    let frame = |ui: &mut Context, clicked: &mut Vec<&'static str>| {
        let _ = ui.grid(3, |ui| {
            for label in ["a0", "b0", "c0", "a1", "b1"] {
                if ui.button(label).clicked {
                    clicked.push(label);
                }
            }
        });
        if ui.button("after").clicked {
            clicked.push("after");
        }
    };
    tb.render(|ui| frame(ui, &mut clicked));
    let (x, y) = tb.find_text("b1").expect("b1 rendered");
    tb.run_with_events(EventBuilder::new().click(x, y).build(), |ui| {
        frame(ui, &mut clicked)
    });
    let (x, y) = tb.find_text("after").expect("after rendered");
    tb.run_with_events(EventBuilder::new().click(x, y).build(), |ui| {
        frame(ui, &mut clicked)
    });
    assert_eq!(clicked, ["b1", "after"]);
}

#[test]
fn grid_gives_each_focusable_widget_one_cell() {
    let mut tb = TestBackend::new(30, 4);
    let mut focused = None;
    let frame = |ui: &mut Context, focused: &mut Option<&'static str>| {
        *focused = None;
        let _ = ui.grid(3, |ui| {
            for label in ["a0", "b0", "c0", "a1", "b1"] {
                if ui.button(label).focused {
                    *focused = Some(label);
                }
            }
        });
    };
    tb.render(|ui| frame(ui, &mut focused));

    // A widget's focus marker travels with the widget instead of taking the
    // cell before it.
    let cell = |label: &str| tb.find_text(label).expect("button rendered");
    let (a0, b0, c0, a1, b1) = (cell("a0"), cell("b0"), cell("c0"), cell("a1"), cell("b1"));
    assert_eq!((a0.1, b0.1, c0.1), (0, 0, 0));
    assert_eq!((a1.1, b1.1), (1, 1));
    assert!(a0.0 < b0.0 && b0.0 < c0.0);
    assert_eq!((a1.0, b1.0), (a0.0, b0.0));

    // The marker still reaches its widget, so a click focuses it.
    tb.run_with_events(EventBuilder::new().click(b1.0, b1.1).build(), |ui| {
        frame(ui, &mut focused)
    });
    tb.render(|ui| frame(ui, &mut focused));
    assert_eq!(focused, Some("b1"));
}

#[test]
fn grid_lays_out_a_form_of_labels_and_inputs_in_two_columns() {
    let mut tb = TestBackend::new(40, 12);
    let mut name = TextInputState::with_placeholder("name");
    let mut agree = false;
    let mut size = SelectState::new(vec!["small", "large"]);
    let mut dark = true;
    tb.render(|ui| {
        let _ = ui.grid(2, |ui| {
            ui.text("Name");
            let _ = ui.text_input(&mut name);
            ui.text("Terms");
            let _ = ui.checkbox("agree", &mut agree);
            ui.text("Size");
            let _ = ui.select(&mut size);
            ui.text("Theme");
            let _ = ui.toggle("dark", &mut dark);
        });
    });
    // Labels fill the left column, one row of the grid each; every widget
    // sits in the right column next to its label.
    let row_of = |text: &str| tb.find_text(text).expect("text rendered");
    for (label, widget) in [
        ("Name", "name"),
        ("Terms", "agree"),
        ("Size", "small"),
        ("Theme", "dark"),
    ] {
        let (label_x, label_y) = row_of(label);
        let (widget_x, widget_y) = row_of(widget);
        assert_eq!(label_x, 0, "{label} is not in the left column:\n{tb}");
        assert!(widget_x >= 20, "{widget} is not in the right column:\n{tb}");
        assert!(
            widget_y >= label_y && widget_y <= label_y + 1,
            "{widget} is not next to {label}:\n{tb}"
        );
    }
}

#[test]
fn grid_keeps_an_overlay_between_its_children_floating() {
    let mut tb = TestBackend::new(30, 7);
    tb.render(|ui| {
        let _ = ui.grid(2, |ui| {
            ui.text("a0");
            let _ = ui.modal(|ui| {
                ui.text("FLOAT");
            });
            ui.text("b0");
            ui.text("a1");
        });
        ui.text("after");
    });
    assert_eq!(tb.find_text("a0"), Some((0, 0)));
    assert_eq!(tb.find_text("b0"), Some((15, 0)));
    assert_eq!(tb.find_text("a1"), Some((0, 1)));
    assert_eq!(tb.find_text("after"), Some((0, 2)));
    let (_, float_row) = tb.find_text("FLOAT").expect("modal content rendered");
    assert_eq!(
        float_row, 3,
        "the modal is centered, not laid out in a cell"
    );
}

// ── screen navigation ────────────────────────────────────────────────

#[test]
fn screen_navigation_follows_a_state_that_moves_within_the_frame() {
    let mut tb = TestBackend::new(30, 4);
    let mut stack = vec![ScreenState::new("home")];
    tb.render(|ui| {
        ui.screen("home", &mut stack[0], |ui| {
            ui.text("HOME");
            ui.push_screen("settings");
        });
        // The same state at a new address: it already navigated this frame,
        // so its destination must wait for the next frame.
        let mut moved = stack.pop().expect("one state");
        ui.screen("settings", &mut moved, |ui| {
            ui.text("SETTINGS");
        });
        stack.push(moved);
    });
    tb.assert_contains("HOME");
    tb.assert_not_contains("SETTINGS");
    assert_eq!(stack[0].current(), "settings");
}

#[test]
fn screen_navigation_does_not_leak_to_another_state_at_the_same_address() {
    let mut tb = TestBackend::new(30, 4);
    let mut slot = ScreenState::new("home");
    let mut other = ScreenState::new("other");
    tb.render(|ui| {
        ui.screen("home", &mut slot, |ui| {
            ui.text("HOME");
            ui.push_screen("settings");
        });
        // `slot` now holds a different state that has not navigated.
        std::mem::swap(&mut slot, &mut other);
        ui.screen("other", &mut slot, |ui| {
            ui.text("OTHER");
        });
    });
    tb.assert_contains("HOME");
    tb.assert_contains("OTHER");
}

// ── select with a long list ──────────────────────────────────────────

fn long_select() -> SelectState {
    SelectState::new(
        (0..500)
            .map(|i| {
                if i == 400 {
                    "item 400 with the widest label".to_string()
                } else {
                    format!("item {i}")
                }
            })
            .collect::<Vec<_>>(),
    )
}

#[test]
fn long_select_dropdown_shows_the_same_frames() {
    let mut tb = TestBackend::new(60, 12);
    let mut state = long_select();
    state.open = true;
    let mut frame = |ui: &mut Context| {
        ui.text("base");
        let _ = ui.row(|ui| {
            let _ = ui.select(&mut state);
        });
        ui.text("below");
    };
    tb.render(&mut frame);
    tb.render(&mut frame);
    assert_frame(
        &tb,
        &[
            "╭────────────────────────────────╮",
            "│▸ item 0                        │",
            "│  item 1                        │",
            "│  item 2                        │",
            "│  item 3                        │",
            "│  item 4                        │",
            "│  item 5                        │",
            "│  item 6                        │",
            "│  item 7                        │",
            "│  item 8                        │",
            "│  item 9                        │",
            "╰────────────────────────────────╯",
        ],
    );

    tb.run_with_events(downs(30), &mut frame);
    assert_frame(
        &tb,
        &[
            "╭────────────────────────────────╮",
            "│  item 0                        │",
            "│  item 1                        │",
            "│  item 2                        │",
            "│  item 3                        │",
            "│  item 4                        │",
            "│  item 5                        │",
            "│  item 6                        │",
            "│  item 7                        │",
            "│  item 8                        │",
            "│  item 9                        │",
            "╰────────────────────────────────╯",
        ],
    );

    tb.run_with_events(EventBuilder::new().key('9').key('9').build(), &mut frame);
    assert_frame(
        &tb,
        &[
            "base",
            "╭──────────╮",
            "│ item 0 ▲ │",
            "╰──────────╯",
            "╭──────────╮",
            "│/99       │",
            "│▸ item 99 │",
            "│  item 199│",
            "│  item 299│",
            "│  item 399│",
            "│  item 499│",
            "╰──────────╯",
        ],
    );

    tb.run_with_events(EventBuilder::new().key('z').key('q').build(), &mut frame);
    assert_frame(
        &tb,
        &[
            "base",
            "╭──────────╮",
            "│ item 0 ▲ │",
            "╰──────────╯",
            "╭──────────────╮",
            "│/99zq         │",
            "│  (no matches)│",
            "╰──────────────╯",
        ],
    );
}

#[test]
fn long_select_picks_the_right_item_by_keyboard_and_mouse() {
    fn frame(ui: &mut Context, state: &mut SelectState) {
        let _ = ui.select(state);
    }
    let mut tb = TestBackend::new(60, 12);
    let mut state = long_select();
    state.open = true;
    tb.render(|ui| frame(ui, &mut state));
    tb.render(|ui| frame(ui, &mut state));

    // The cursor may run past the visible rows; Enter still picks its item.
    let mut events = downs(450);
    events.extend(EventBuilder::new().key_code(KeyCode::Enter).build());
    tb.run_with_events(events, |ui| frame(ui, &mut state));
    assert_eq!(state.selected, 450);
    assert!(!state.open);

    // Reopen, filter, then click the third match.
    tb.run_with_events(
        EventBuilder::new()
            .key_code(KeyCode::Enter)
            .key('9')
            .key('9')
            .build(),
        |ui| frame(ui, &mut state),
    );
    tb.render(|ui| frame(ui, &mut state));
    let (x, y) = tb.find_text("item 299").expect("third match is visible");
    tb.run_with_events(EventBuilder::new().click(x, y).build(), |ui| {
        frame(ui, &mut state)
    });
    assert_eq!(state.selected, 299);
    assert!(!state.open);
}

#[test]
fn long_select_ignores_a_click_on_the_dropdown_border() {
    fn frame(ui: &mut Context, state: &mut SelectState) {
        let _ = ui.select(state);
    }
    let mut tb = TestBackend::new(60, 12);
    let mut state = long_select();
    state.open = true;
    tb.render(|ui| frame(ui, &mut state));
    tb.render(|ui| frame(ui, &mut state));
    // The panel fills the screen: rows 1..=10 show items 0..=9 and row 11 is
    // the bottom border, drawn where item 10 would be.
    tb.assert_line_contains(10, "item 9");
    tb.assert_line_contains(11, "╰");
    tb.run_with_events(EventBuilder::new().click(3, 11).build(), |ui| {
        frame(ui, &mut state)
    });
    assert_eq!(state.selected, 0);
    assert!(state.open);
}

#[test]
fn select_filter_follows_the_query_and_replaced_items() {
    fn frame(ui: &mut Context, state: &mut SelectState) {
        let _ = ui.select(state);
    }
    let mut tb = TestBackend::new(30, 10);
    let mut state = SelectState::new(vec!["apple", "banana", "cherry"]);
    state.open = true;
    state.filter = "b".to_string();
    tb.render(|ui| frame(ui, &mut state));
    tb.render(|ui| frame(ui, &mut state));
    tb.assert_contains("banana");
    tb.assert_not_contains("cherry");

    // The query is a public field and may change between frames.
    state.filter = "ch".to_string();
    tb.render(|ui| frame(ui, &mut state));
    tb.assert_contains("cherry");
    tb.assert_not_contains("banana");

    state.filter = "b".to_string();
    state.set_items(vec!["blueberry", "cherry", "bilberry"]);
    tb.render(|ui| frame(ui, &mut state));
    tb.assert_contains("blueberry");
    tb.assert_contains("bilberry");
    tb.assert_not_contains("cherry");
    tb.assert_not_contains("banana");
}

#[test]
fn open_select_frame_does_not_allocate_per_hidden_item() {
    let allocations = |items: usize| {
        let mut tb = TestBackend::new(60, 12);
        let mut state =
            SelectState::new((0..items).map(|i| format!("item {i}")).collect::<Vec<_>>());
        state.open = true;
        let mut frame = |ui: &mut Context| {
            let _ = ui.select(&mut state);
        };
        for _ in 0..3 {
            tb.render(&mut frame);
        }
        count_allocations(|| tb.render(&mut frame))
    };
    let small = allocations(20);
    let large = allocations(5_000);
    assert!(
        large <= small * 2,
        "a frame with 5000 items allocated {large} times, with 20 items {small} times"
    );
}

// ── command palette with a long list ─────────────────────────────────

fn long_palette() -> CommandPaletteState {
    let mut state = CommandPaletteState::new(
        (0..500)
            .map(|i| {
                let label = if i == 400 {
                    "command 400 with the widest label".to_string()
                } else {
                    format!("cmd {i}")
                };
                let description = if i == 300 {
                    "description 300, wider than every command label".to_string()
                } else {
                    format!("description {i}")
                };
                let command = PaletteCommand::new(label, description);
                if i == 2 {
                    command.shortcut("Ctrl+K")
                } else {
                    command
                }
            })
            .collect(),
    );
    state.open = true;
    state
}

#[test]
fn long_command_palette_shows_the_same_frames() {
    let mut tb = TestBackend::new(60, 14);
    let mut state = long_palette();
    let mut frame = |ui: &mut Context| {
        ui.text("base");
        let _ = ui.command_palette(&mut state);
    };
    tb.render(&mut frame);
    assert_frame(
        &tb,
        &[
            "base      ╭─────────────────────────────────────╮",
            "          │                                     │",
            "          │ ╭─────────────────────────────────╮ │",
            "          │ │ Type to search...               │ │",
            "          │ ╰─────────────────────────────────╯ │",
            "          │ ▸ cmd 0                             │",
            "          │     description 0                   │",
            "          │   cmd 1                             │",
            "          │   cmd 2  (Ctrl+K)                   │",
            "          │   cmd 3                             │",
            "          │   cmd 4                             │",
            "          │   cmd 5                             │",
            "          │                                     │",
            "          ╰─────────────────────────────────────╯",
        ],
    );

    // The selection runs past the visible rows.
    tb.run_with_events(downs(30), &mut frame);
    assert_frame(
        &tb,
        &[
            "base      ╭─────────────────────────────────────╮",
            "          │                                     │",
            "          │ ╭─────────────────────────────────╮ │",
            "          │ │ Type to search...               │ │",
            "          │ ╰─────────────────────────────────╯ │",
            "          │   cmd 0                             │",
            "          │   cmd 1                             │",
            "          │   cmd 2  (Ctrl+K)                   │",
            "          │   cmd 3                             │",
            "          │   cmd 4                             │",
            "          │   cmd 5                             │",
            "          │   cmd 6                             │",
            "          │                                     │",
            "          ╰─────────────────────────────────────╯",
        ],
    );

    // A hidden selected row still sizes the palette by its description.
    tb.run_with_events(downs(270), &mut frame);
    assert_frame(
        &tb,
        &[
            "ba╭─────────────────────────────────────────────────────╮",
            "  │                                                     │",
            "  │ ╭─────────────────────────────────────────────────╮ │",
            "  │ │ Type to search...                               │ │",
            "  │ ╰─────────────────────────────────────────────────╯ │",
            "  │   cmd 0                                             │",
            "  │   cmd 1                                             │",
            "  │   cmd 2  (Ctrl+K)                                   │",
            "  │   cmd 3                                             │",
            "  │   cmd 4                                             │",
            "  │   cmd 5                                             │",
            "  │   cmd 6                                             │",
            "  │                                                     │",
            "  ╰─────────────────────────────────────────────────────╯",
        ],
    );

    tb.run_with_events(EventBuilder::new().key('9').key('9').build(), &mut frame);
    assert_frame(
        &tb,
        &[
            "base               ╭───────────────────╮",
            "                   │                   │",
            "                   │ ╭───────────────╮ │",
            "                   │ │ 99            │ │",
            "                   │ ╰───────────────╯ │",
            "                   │ ▸ cmd 9           │",
            "                   │     description 9 │",
            "                   │   cmd 90          │",
            "                   │   cmd 91          │",
            "                   │   cmd 92          │",
            "                   │   cmd 93          │",
            "                   │   cmd 94          │",
            "                   │                   │",
            "                   ╰───────────────────╯",
        ],
    );

    tb.run_with_events(EventBuilder::new().key('z').key('q').build(), &mut frame);
    assert_frame(
        &tb,
        &[
            "base",
            "",
            "",
            "                 ╭────────────────────────╮",
            "                 │                        │",
            "                 │ ╭────────────────────╮ │",
            "                 │ │ 99zq               │ │",
            "                 │ ╰────────────────────╯ │",
            "                 │   No matching commands │",
            "                 │                        │",
            "                 ╰────────────────────────╯",
        ],
    );
}

#[test]
fn long_command_palette_confirms_a_hidden_selection() {
    let mut tb = TestBackend::new(60, 14);
    let mut state = long_palette();
    let mut frame = |ui: &mut Context| {
        let _ = ui.command_palette(&mut state);
    };
    tb.render(&mut frame);
    let mut events = downs(450);
    events.extend(EventBuilder::new().key_code(KeyCode::Enter).build());
    tb.run_with_events(events, &mut frame);
    assert_eq!(state.last_selected, Some(450));
    assert!(!state.open);
}

#[test]
fn open_command_palette_frame_does_not_allocate_per_hidden_command() {
    let allocations = |commands: usize| {
        let mut tb = TestBackend::new(60, 14);
        let mut state = CommandPaletteState::new(
            (0..commands)
                .map(|i| PaletteCommand::new(format!("cmd {i}"), format!("description {i}")))
                .collect(),
        );
        state.open = true;
        let mut frame = |ui: &mut Context| {
            let _ = ui.command_palette(&mut state);
        };
        for _ in 0..3 {
            tb.render(&mut frame);
        }
        count_allocations(|| tb.render(&mut frame))
    };
    let small = allocations(20);
    let large = allocations(5_000);
    assert!(
        large <= small * 2,
        "a frame with 5000 commands allocated {large} times, with 20 commands {small} times"
    );
}

#[test]
fn command_palette_backspace_works_with_a_cursor_past_the_input() {
    let mut tb = TestBackend::new(60, 14);
    let mut state = CommandPaletteState::new(vec![PaletteCommand::new("Open", "open a file")]);
    state.open = true;
    state.input = "abc".to_string();
    state.cursor = 10;
    tb.run_with_events(
        EventBuilder::new().key_code(KeyCode::Backspace).build(),
        |ui| {
            let _ = ui.command_palette(&mut state);
        },
    );
    assert_eq!(state.input, "ab");
    assert_eq!(state.cursor, 2);
}

// ── multi-select ─────────────────────────────────────────────────────

#[test]
fn multi_select_reports_the_net_change_of_a_frame() {
    let mut tb = TestBackend::new(30, 6);
    let mut state = MultiSelectState::new(vec!["one", "two", "three"]);
    let mut changed = false;
    let mut frame = |ui: &mut Context, changed: &mut bool| {
        *changed = ui.multi_select(&mut state).changed;
    };

    tb.run_with_events(EventBuilder::new().key(' ').build(), |ui| {
        frame(ui, &mut changed)
    });
    assert!(changed);

    // Toggling the same row twice leaves the selection as it was.
    tb.run_with_events(EventBuilder::new().key(' ').key(' ').build(), |ui| {
        frame(ui, &mut changed)
    });
    assert!(!changed);

    tb.run_with_events(
        EventBuilder::new()
            .key_code(KeyCode::Down)
            .key(' ')
            .key_code(KeyCode::Down)
            .key(' ')
            .key(' ')
            .build(),
        |ui| frame(ui, &mut changed),
    );
    assert!(changed);

    tb.render(|ui| frame(ui, &mut changed));
    assert!(!changed);
    drop(frame);
    assert_eq!(state.selected_items(), ["one", "two"]);
}

// ── gutter highlights ────────────────────────────────────────────────

/// Background of the gutter cell and of the content cell on each row.
fn gutter_backgrounds(tb: &TestBackend, rows: u32) -> Vec<(Option<Color>, Option<Color>)> {
    let content_x = column_of(tb, "line");
    (0..rows)
        .map(|y| {
            (
                tb.buffer().get(0, y).style.bg,
                tb.buffer().get(content_x, y).style.bg,
            )
        })
        .collect()
}

/// Render `ranges` scrolled to `offset`, after moving the focused highlight
/// forward `advance` times, and compare each row against the documented rule:
/// the first range containing a line decides.
fn assert_gutter_matches_first_range(ranges: &[HighlightRange], advance: usize, offset: usize) {
    const ROWS: u32 = 12;
    let mut tb = TestBackend::new(40, ROWS);
    let mut scroll = ScrollState::new();
    scroll.set_highlights(ranges);
    for _ in 0..advance {
        scroll.highlight_next();
    }
    scroll.offset = offset;
    let current = scroll.current_highlight();
    let mut colors = None;
    tb.render(|ui| {
        let theme = *ui.theme();
        colors = Some((theme.accent, theme.surface_hover, theme.surface));
        let response = ui.scrollable_with_gutter(
            &mut scroll,
            GutterOpts::line_numbers(40_000, ROWS),
            |ui, line| {
                ui.text(format!("line {line}"));
            },
        );
        assert_eq!(response.total_highlights, ranges.len());
        assert_eq!(response.current_highlight, current);
    });
    let (accent, surface_hover, surface) = colors.expect("frame rendered");
    let expected: Vec<(Option<Color>, Option<Color>)> = (0..ROWS as usize)
        .map(|row| {
            let line = scroll.offset + row;
            let hit = ranges
                .iter()
                .position(|r| line >= r.start_line && line - r.start_line < r.line_count);
            match hit {
                Some(index) if Some(index) == current => (Some(accent), Some(surface_hover)),
                Some(_) => (Some(surface_hover), Some(surface)),
                None => (None, None),
            }
        })
        .collect();
    assert_eq!(gutter_backgrounds(&tb, ROWS), expected);
}

#[test]
fn gutter_highlights_follow_the_first_matching_range() {
    // Sorted and disjoint.
    assert_gutter_matches_first_range(
        &[
            HighlightRange::line(2),
            HighlightRange::span(5, 2),
            HighlightRange::line(9),
        ],
        1,
        0,
    );
    // Unsorted.
    assert_gutter_matches_first_range(
        &[
            HighlightRange::line(9),
            HighlightRange::span(5, 2),
            HighlightRange::line(2),
        ],
        0,
        0,
    );
    // Overlapping: the earliest range in the list wins, even when a later
    // one is the focused highlight.
    assert_gutter_matches_first_range(
        &[
            HighlightRange::span(1, 8),
            HighlightRange::line(3),
            HighlightRange::span(2, 2),
        ],
        0,
        0,
    );
    // Adjacent ranges and an empty range built through the public fields.
    assert_gutter_matches_first_range(
        &[
            HighlightRange::span(1, 2),
            HighlightRange {
                start_line: 3,
                line_count: 0,
            },
            HighlightRange::span(3, 2),
            HighlightRange::line(5),
        ],
        0,
        0,
    );
    // Duplicates.
    assert_gutter_matches_first_range(&[HighlightRange::line(4), HighlightRange::line(4)], 0, 0);
}

#[test]
fn gutter_highlights_with_thousands_of_ranges() {
    let sorted: Vec<HighlightRange> = (0..10_000).map(|i| HighlightRange::line(i * 3)).collect();
    assert_gutter_matches_first_range(&sorted, 0, 0);
    assert_gutter_matches_first_range(&sorted, 0, 14_999);
    assert_gutter_matches_first_range(&sorted, 0, 29_990);

    let mut reversed = sorted.clone();
    reversed.reverse();
    assert_gutter_matches_first_range(&reversed, 0, 14_999);
}

// ── public state fields set out of range ─────────────────────────────

#[test]
fn highlight_range_at_the_last_line_index_does_not_overflow() {
    let last = HighlightRange::line(usize::MAX);
    assert!(last.contains(usize::MAX));
    assert!(!last.contains(0));
    let tail = HighlightRange::span(usize::MAX - 1, 5);
    assert!(tail.contains(usize::MAX - 1));
    assert!(tail.contains(usize::MAX));
    assert!(!tail.contains(usize::MAX - 2));

    let mut tb = TestBackend::new(30, 5);
    let mut scroll = ScrollState::new();
    scroll.set_highlights(&[HighlightRange::line(1), last, tail]);
    tb.render(|ui| {
        let _ = ui.scrollable_with_gutter(&mut scroll, GutterOpts::line_numbers(50, 5), |ui, n| {
            ui.text(format!("line {n}"));
        });
    });
    tb.assert_contains("line 4");

    // Jumping to a highlight far past the content clamps to the last page.
    scroll.highlight_next();
    assert_eq!(scroll.current_highlight(), Some(1));
    assert_eq!(scroll.offset, 45);
}

#[test]
fn scroll_to_highlight_with_an_offset_past_the_end_does_not_overflow() {
    let mut scroll = ScrollState::new();
    scroll.set_highlights(&[HighlightRange::line(usize::MAX)]);
    let mut tb = TestBackend::new(30, 5);
    tb.render(|ui| {
        let _ = ui.scrollable_with_gutter(&mut scroll, GutterOpts::line_numbers(50, 5), |ui, n| {
            ui.text(format!("line {n}"));
        });
    });
    scroll.offset = usize::MAX;
    scroll.scroll_to_current_highlight();
    assert_eq!(scroll.offset, 45);
}

#[test]
fn scrollbar_survives_an_offset_past_the_end() {
    fn frame(ui: &mut Context, scroll: &mut ScrollState) {
        let _ = ui.row(|ui| {
            // Drawn before the scrollable clamps the offset for this frame.
            let _ = ui.scrollbar(scroll);
            let _ = ui.scrollable(scroll).grow(1).col(|ui| {
                for i in 0..40 {
                    ui.text(format!("row {i}"));
                }
            });
        });
    }
    let mut tb = TestBackend::new(20, 6);
    let mut scroll = ScrollState::new();
    for _ in 0..4 {
        tb.render(|ui| frame(ui, &mut scroll));
    }
    tb.assert_contains("row 0");
    assert_eq!(tb.buffer().get(0, 0).symbol.as_str(), "█");

    // "Jump to the end" written straight into the public field.
    scroll.offset = usize::MAX;
    tb.render(|ui| frame(ui, &mut scroll));
    assert_eq!(scroll.offset, 34);
    tb.assert_contains("row 39");
    assert_eq!(tb.buffer().get(0, 5).symbol.as_str(), "█");
    assert_eq!(tb.buffer().get(0, 0).symbol.as_str(), "│");
}

#[test]
fn color_picker_with_a_huge_column_count_navigates_without_overflow() {
    let mut tb = TestBackend::new(40, 8);
    let mut picker = ColorPickerState::new(vec![
        Color::Rgb(255, 0, 0),
        Color::Rgb(0, 255, 0),
        Color::Rgb(0, 0, 255),
    ]);
    picker.columns = usize::MAX;
    picker.selected = 1;
    tb.render(|ui| picker_frame(ui, &mut picker));
    tb.run_with_events(
        EventBuilder::new()
            .key_code(KeyCode::Down)
            .key_code(KeyCode::Up)
            .key_code(KeyCode::Right)
            .build(),
        |ui| picker_frame(ui, &mut picker),
    );
    assert_eq!(picker.selected, 2);
    tb.run_with_events(
        EventBuilder::new()
            .key_code(KeyCode::Right)
            .key_code(KeyCode::Left)
            .key_code(KeyCode::Left)
            .build(),
        |ui| picker_frame(ui, &mut picker),
    );
    assert_eq!(picker.selected, 0);
}

#[test]
fn color_picker_hex_cursor_past_the_end_edits_the_end() {
    let mut tb = TestBackend::new(40, 8);
    let mut picker = ColorPickerState::new(vec![Color::Rgb(255, 0, 0)]);
    picker.mode = PickerMode::Hex;
    picker.hex_input.value = "#12".to_string();
    picker.hex_input.cursor = usize::MAX;
    tb.render(|ui| picker_frame(ui, &mut picker));
    tb.run_with_events(EventBuilder::new().key('a').build(), |ui| {
        picker_frame(ui, &mut picker)
    });
    assert_eq!(picker.hex_input.value, "#12a");
    assert_eq!(picker.hex_input.cursor, 4);

    picker.hex_input.cursor = 40;
    tb.run_with_events(
        EventBuilder::new().key_code(KeyCode::Backspace).build(),
        |ui| picker_frame(ui, &mut picker),
    );
    assert_eq!(picker.hex_input.value, "#12");
    assert_eq!(picker.hex_input.cursor, 3);
}

fn picker_frame(ui: &mut Context, picker: &mut ColorPickerState) {
    let _ = ui.color_picker(picker);
}
