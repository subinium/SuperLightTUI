//! Collections regressions: table multi-selection identity across view
//! rebuilds and row edits, calendar selection as an absolute date, and tree
//! rendering parity for large and deep trees.

#![allow(unused_must_use)]

use slt::{
    CalendarState, Context, EventBuilder, KeyCode, KeyModifiers, TestBackend,
    widgets::{DirectoryTreeState, TableState, TreeNode, TreeState},
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

// ── Allocation counting ──────────────────────────────────────────────────

/// Counts allocations per thread, so a measurement sees only the test that
/// takes it however the harness schedules the others.
struct CountingAllocator;

thread_local! {
    // Const-initialised: reading it from inside the allocator never allocates.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // `try_with` fails only during thread teardown, when nothing measures.
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

/// Allocations made by the current thread while `f` runs.
fn allocations_during<R>(f: impl FnOnce() -> R) -> (R, usize) {
    let before = ALLOCATIONS.with(Cell::get);
    let result = f();
    (result, ALLOCATIONS.with(Cell::get) - before)
}

// ── Table: multi-selection follows data rows ─────────────────────────────

fn people() -> TableState {
    TableState::new(
        vec!["Name", "Age"],
        vec![
            vec!["carol", "31"],
            vec!["alice", "45"],
            vec!["bob", "27"],
            vec!["dave", "52"],
        ],
    )
}

/// First cell of every multi-selected row, in ascending view order.
fn selected_names(table: &TableState) -> Vec<String> {
    table
        .selected_rows()
        .iter()
        .map(|row| row[0].clone())
        .collect()
}

#[test]
fn table_multi_selection_follows_rows_across_sort() {
    let mut table = people();
    table.multi_selected.extend([0usize, 2]); // carol, bob

    table.sort_by(0); // alice, bob, carol, dave
    assert_eq!(selected_names(&table), ["bob", "carol"]);
    assert!(table.is_row_selected(1) && table.is_row_selected(2));

    table.toggle_sort(0); // descending: dave, carol, bob, alice
    assert_eq!(selected_names(&table), ["carol", "bob"]);

    table.sort_by(1); // by age: bob 27, carol 31, alice 45, dave 52
    assert_eq!(selected_names(&table), ["bob", "carol"]);

    table.clear_sort(); // data order again
    assert_eq!(selected_names(&table), ["carol", "bob"]);
    assert_eq!(table.multi_selected.len(), 2);
}

#[test]
fn table_multi_selection_follows_rows_across_filter() {
    let mut table = people();
    table.multi_selected.extend([1usize, 2]); // alice, bob

    // Only "bob" matches; it moves from view row 2 to view row 0.
    table.set_filter("bob");
    assert_eq!(table.visible_indices(), [2]);
    assert_eq!(selected_names(&table), ["bob"]);

    // The set holds view indices, so a row hidden by the filter leaves it and
    // stays unselected when the filter is lifted.
    table.set_filter("");
    assert_eq!(selected_names(&table), ["bob"]);
    assert!(table.is_row_selected(2));
}

#[test]
fn table_multi_selection_follows_rows_across_row_edits() {
    let mut table = people();
    table.multi_selected.extend([2usize, 3]); // bob, dave

    assert_eq!(
        table.remove_row(0).map(|row| row[0].clone()),
        Some("carol".to_string())
    );
    assert_eq!(selected_names(&table), ["bob", "dave"]);

    assert!(table.insert_row(0, vec!["erin", "19"]));
    assert_eq!(selected_names(&table), ["bob", "dave"]);

    // Removing a selected row drops only that row from the selection.
    let bob = table
        .rows()
        .iter()
        .position(|row| row[0] == "bob")
        .expect("bob is still a row");
    table.remove_row(bob);
    assert_eq!(selected_names(&table), ["dave"]);

    // Sorted and filtered views take the same edits.
    let mut table = people();
    table.sort_by(0); // alice, bob, carol, dave
    table.multi_selected.extend([1usize, 3]); // bob, dave
    assert!(table.insert_row(0, vec!["aaron", "60"]));
    assert_eq!(selected_names(&table), ["bob", "dave"]);
    table.push_row(vec!["abel", "33"]);
    assert_eq!(selected_names(&table), ["bob", "dave"]);
    table.remove_row(0); // aaron
    assert_eq!(selected_names(&table), ["bob", "dave"]);
    table.set_filter("a"); // abel, alice, carol, dave
    assert_eq!(selected_names(&table), ["dave"]);
}

#[test]
fn table_header_click_keeps_selection_and_range_anchor_on_their_rows() {
    let mut table = people();
    let mut tb = TestBackend::new(40, 10);
    let mut app = |ui: &mut Context| {
        ui.table(&mut table);
    };
    tb.step(Vec::new(), &mut app);
    // Body rows start below the header and the rule: "carol" is at y = 2.
    tb.step(EventBuilder::new().click(1, 2).build(), &mut app);
    // Sort ascending by name: alice, bob, carol, dave.
    tb.step(EventBuilder::new().click(1, 0).build(), &mut app);
    // Shift+click "dave" (view row 3) extends from the anchor row "carol".
    tb.step(
        EventBuilder::new()
            .click_with(1, 5, KeyModifiers::SHIFT)
            .build(),
        &mut app,
    );
    assert_eq!(table.sort_column, Some(0));
    assert_eq!(selected_names(&table), ["carol", "dave"]);
}

/// Row edits must leave the same view a table built from scratch would have.
#[test]
fn table_row_edits_match_a_rebuilt_table() {
    let seed: Vec<Vec<String>> = [
        "pear", "Apple", "10", "9", "fig", "apple", "2", "kiwi", "1a", "Fig",
    ]
    .iter()
    .enumerate()
    .map(|(index, name)| vec![name.to_string(), format!("row {index}")])
    .collect();

    for sort in [
        None,
        Some((0usize, true)),
        Some((0, false)),
        Some((1, true)),
    ] {
        for filter in ["", "a", "row 1", "i"] {
            let mut table = TableState::new(vec!["Name", "Note"], seed.clone());
            if let Some((column, ascending)) = sort {
                table.sort_by(column);
                if !ascending {
                    table.toggle_sort(column);
                }
            }
            table.set_filter(filter);

            let edits: [(bool, usize); 8] = [
                (false, 0),
                (true, 0),
                (false, 4),
                (true, 3),
                (false, 8),
                (true, 9),
                (false, 2),
                (true, 5),
            ];
            for (step, (insert, index)) in edits.into_iter().enumerate() {
                if insert {
                    let name = ["apple", "7", "Zed", "fig"][step % 4];
                    assert!(table.insert_row(index, vec![name.to_string(), format!("new {step}")]));
                } else {
                    assert!(table.remove_row(index).is_some());
                }

                let mut fresh = TableState::new(vec!["Name", "Note"], table.rows().to_vec());
                if let Some((column, ascending)) = sort {
                    fresh.sort_by(column);
                    if !ascending {
                        fresh.toggle_sort(column);
                    }
                }
                fresh.set_filter(filter);
                assert_eq!(
                    table.visible_indices(),
                    fresh.visible_indices(),
                    "sort {sort:?}, filter {filter:?}, step {step}"
                );

                // Column widths follow the edit as well.
                let mut edited_tb = TestBackend::new(60, 16);
                let mut fresh_tb = TestBackend::new(60, 16);
                edited_tb.render(|ui| {
                    ui.table(&mut table);
                });
                fresh_tb.render(|ui| {
                    ui.table(&mut fresh);
                });
                assert_eq!(
                    edited_tb.to_string_trimmed(),
                    fresh_tb.to_string_trimmed(),
                    "sort {sort:?}, filter {filter:?}, step {step}"
                );
            }
        }
    }
}

/// One step of the random table workload below.
#[derive(Debug, Clone)]
enum TableOp {
    Insert(usize, &'static str),
    Remove(usize),
    Push(&'static str),
    SortBy(usize),
    ToggleSort(usize),
    ClearSort,
    Filter(&'static str),
    Select(usize),
}

fn table_op() -> impl proptest::strategy::Strategy<Value = TableOp> {
    use proptest::prelude::*;
    // Names repeat and mix numbers with text, so sorted views have ties.
    let name = prop::sample::select(vec!["a", "B", "b", "10", "9", "1a", "ab"]);
    let filter = prop::sample::select(vec!["", "a", "b", "1", "r1", "zz"]);
    prop_oneof![
        (0usize..12, name.clone()).prop_map(|(at, name)| TableOp::Insert(at, name)),
        (0usize..12).prop_map(TableOp::Remove),
        name.prop_map(TableOp::Push),
        (0usize..2).prop_map(TableOp::SortBy),
        (0usize..2).prop_map(TableOp::ToggleSort),
        Just(TableOp::ClearSort),
        filter.prop_map(TableOp::Filter),
        (0usize..12).prop_map(TableOp::Select),
    ]
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(256))]

    /// After any mix of edits, sorts and filters the view equals the view of
    /// a table built from scratch, and the multi-selection is exactly the
    /// set of rows that were selected and never left the view.
    #[test]
    fn table_view_and_selection_survive_any_edit_sequence(
        ops in proptest::collection::vec(table_op(), 1..40),
    ) {
        use std::collections::BTreeSet;

        let mut next_id = 0usize;
        let mut new_row = |name: &str| {
            next_id += 1;
            vec![name.to_string(), format!("r{next_id}")]
        };
        let seed: Vec<Vec<String>> = ["b", "a", "10", "9"].iter().map(|name| new_row(name)).collect();
        let mut table = TableState::new(vec!["Name", "Id"], seed);
        let mut sort: Option<(usize, bool)> = None;
        let mut filter = "";
        // Ids of the rows the model expects to be selected.
        let mut selected: BTreeSet<String> = BTreeSet::new();

        for op in ops {
            match op {
                TableOp::Insert(at, name) => {
                    let at = at % (table.row_count() + 1);
                    proptest::prop_assert!(table.insert_row(at, new_row(name)));
                }
                TableOp::Remove(at) => {
                    if table.row_count() > 0 {
                        let at = at % table.row_count();
                        let removed = table.remove_row(at).expect("index is in range");
                        selected.remove(&removed[1]);
                    }
                }
                TableOp::Push(name) => table.push_row(new_row(name)),
                TableOp::SortBy(column) => {
                    table.sort_by(column);
                    sort = Some((column, true));
                }
                TableOp::ToggleSort(column) => {
                    table.toggle_sort(column);
                    sort = match sort {
                        Some((current, ascending)) if current == column => {
                            Some((column, !ascending))
                        }
                        _ => Some((column, true)),
                    };
                }
                TableOp::ClearSort => {
                    table.clear_sort();
                    sort = None;
                }
                TableOp::Filter(text) => {
                    table.set_filter(text);
                    filter = text;
                }
                TableOp::Select(view) => {
                    if !table.visible_indices().is_empty() {
                        let view = view % table.visible_indices().len();
                        let id = table.rows()[table.visible_indices()[view]][1].clone();
                        if table.multi_selected.insert(view) {
                            selected.insert(id);
                        } else {
                            table.multi_selected.remove(&view);
                            selected.remove(&id);
                        }
                    }
                }
            }

            let mut fresh = TableState::new(vec!["Name", "Id"], table.rows().to_vec());
            if let Some((column, ascending)) = sort {
                fresh.sort_by(column);
                if !ascending {
                    fresh.toggle_sort(column);
                }
            }
            fresh.set_filter(filter);
            proptest::prop_assert_eq!(table.sort_column, sort.map(|(column, _)| column));
            proptest::prop_assert_eq!(table.visible_indices(), fresh.visible_indices());

            // A row that a filter hides leaves the selection for good.
            let visible: BTreeSet<&str> = table
                .visible_indices()
                .iter()
                .map(|&data| table.rows()[data][1].as_str())
                .collect();
            selected.retain(|id| visible.contains(id.as_str()));
            let actual: BTreeSet<String> = table
                .selected_rows()
                .iter()
                .map(|row| row[1].clone())
                .collect();
            proptest::prop_assert_eq!(&actual, &selected);
            proptest::prop_assert_eq!(table.multi_selected.len(), selected.len());
        }
    }
}

// ── Calendar: the selection is a date, not a day number ──────────────────

/// Walk the cursor from day 1 to `day` and commit it with Enter.
fn select_day(tb: &mut TestBackend, state: &mut CalendarState, day: u32) {
    let mut events = EventBuilder::new();
    for _ in 1..day {
        events = events.key_code(KeyCode::Right);
    }
    tb.render_with_events(events.key_code(KeyCode::Enter).build(), 0, 1, |ui| {
        ui.calendar(state);
    });
}

/// Whether the grid cell showing `label` carries a background fill.
fn day_is_highlighted(tb: &TestBackend, label: &str) -> bool {
    // Day cells start on the third row (title, weekday header, then weeks).
    let (x, y) = (2..8)
        .find_map(|y| {
            // Padded on both sides so the first and last day of a week match.
            let line = format!(" {} ", tb.line(y));
            let column = line.find(&format!(" {label} "))?;
            Some((column as u32, y))
        })
        .unwrap_or_else(|| panic!("day {label} is not on screen:\n{}", tb.to_string_trimmed()));
    tb.buffer().get(x, y).style.bg.is_some()
}

#[test]
fn calendar_selected_date_stays_on_its_month_while_paging() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = CalendarState::from_ym(2024, 6);
    select_day(&mut tb, &mut state, 15);
    assert_eq!(state.selected_date(), Some((2024, 6, 15)));
    assert!(day_is_highlighted(&tb, "15"));

    state.next_month();
    assert_eq!((state.year, state.month), (2024, 7));
    assert_eq!(
        state.selected_date(),
        Some((2024, 6, 15)),
        "paging selects nothing in July"
    );
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert!(
        !day_is_highlighted(&tb, "15"),
        "July 15 was never selected:\n{}",
        tb.to_string_trimmed()
    );
    assert_eq!(state.selected_date(), Some((2024, 6, 15)));

    state.prev_month();
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert!(day_is_highlighted(&tb, "15"));
    assert_eq!(state.selected_date(), Some((2024, 6, 15)));
}

#[test]
fn calendar_paging_keys_and_cursor_travel_keep_the_selected_date() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = CalendarState::from_ym(2024, 6);
    select_day(&mut tb, &mut state, 10);

    let mut changed = true;
    tb.run_with_events(EventBuilder::new().key(']').build(), |ui| {
        changed = ui.calendar(&mut state).changed;
    });
    assert_eq!((state.year, state.month), (2024, 7));
    assert_eq!(state.selected_date(), Some((2024, 6, 10)));
    assert!(!changed, "paging does not change the selection");

    // Walking the cursor across a month boundary pages the view too.
    let mut state = CalendarState::from_ym(2024, 6);
    select_day(&mut tb, &mut state, 28);
    let mut events = EventBuilder::new();
    for _ in 0..5 {
        events = events.key_code(KeyCode::Right);
    }
    tb.run_with_events(events.build(), |ui| {
        ui.calendar(&mut state);
    });
    assert_eq!((state.year, state.month), (2024, 7));
    assert_eq!(state.selected_date(), Some((2024, 6, 28)));
    assert!(!day_is_highlighted(&tb, "28"));

    // Selecting in the new month moves the selection there.
    let mut changed = false;
    tb.run_with_events(
        EventBuilder::new()
            .key_code(KeyCode::Left)
            .key_code(KeyCode::Left)
            .key_code(KeyCode::Down)
            .key_code(KeyCode::Down)
            .key_code(KeyCode::Down)
            .key_code(KeyCode::Down)
            .key_code(KeyCode::Up)
            .key_code(KeyCode::Enter)
            .build(),
        |ui| {
            changed = ui.calendar(&mut state).changed;
        },
    );
    // July 3 - 2 = July 1, + 28 - 7 = July 22.
    assert_eq!(state.selected_date(), Some((2024, 7, 22)));
    assert!(changed);
    assert!(day_is_highlighted(&tb, "22"));
}

#[test]
fn calendar_same_day_number_in_another_month_reports_a_change() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = CalendarState::from_ym(2024, 6);
    select_day(&mut tb, &mut state, 1);
    assert_eq!(state.selected_date(), Some((2024, 6, 1)));

    let mut changed = false;
    tb.run_with_events(
        EventBuilder::new()
            .key(']')
            .key_code(KeyCode::Enter)
            .build(),
        |ui| {
            changed = ui.calendar(&mut state).changed;
        },
    );
    assert_eq!(state.selected_date(), Some((2024, 7, 1)));
    assert!(changed, "June 1 to July 1 is a different date");
}

#[test]
fn calendar_selection_survives_a_shorter_month() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = CalendarState::from_ym(2024, 1);
    select_day(&mut tb, &mut state, 31);
    assert_eq!(state.selected_date(), Some((2024, 1, 31)));

    state.next_month(); // February has 29 days in 2024
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    state.prev_month();
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert_eq!(
        state.selected_date(),
        Some((2024, 1, 31)),
        "a detour through February must not move the selection"
    );
    assert!(day_is_highlighted(&tb, "31"));
}

#[test]
fn calendar_public_selected_day_field_still_selects_and_clears() {
    let mut state = CalendarState::from_ym(2024, 6);
    state.selected_day = Some(9);
    assert_eq!(state.selected_date(), Some((2024, 6, 9)));

    // A day assigned before paging belongs to the month it was assigned in.
    state.next_month();
    assert_eq!(state.selected_date(), Some((2024, 6, 9)));

    // Assigning another day selects it in the month shown now.
    state.selected_day = Some(4);
    assert_eq!(state.selected_date(), Some((2024, 7, 4)));
    let mut tb = TestBackend::new(40, 12);
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert!(day_is_highlighted(&tb, " 4"));

    state.prev_month();
    state.selected_day = None;
    assert_eq!(state.selected_date(), None);
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert_eq!(state.selected_date(), None);

    // Out-of-range days are clamped to the month they were assigned in.
    let mut state = CalendarState::from_ym(2024, 2);
    state.selected_day = Some(31);
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert_eq!(state.selected_date(), Some((2024, 2, 29)));
}

#[test]
fn calendar_set_selected_date_selects_a_date_in_any_month() {
    let mut tb = TestBackend::new(40, 12);
    let mut state = CalendarState::from_ym(2024, 6);
    select_day(&mut tb, &mut state, 15);
    state.next_month();

    // The same day number in the month now shown: the field alone cannot
    // express this, since it already holds 15.
    assert!(state.set_selected_date(2024, 7, 15));
    assert_eq!(state.selected_date(), Some((2024, 7, 15)));
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert!(day_is_highlighted(&tb, "15"));

    // A date outside the displayed month is selected without paging to it.
    assert!(state.set_selected_date(2025, 1, 31));
    assert_eq!((state.year, state.month), (2024, 7));
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    assert!(!day_is_highlighted(&tb, "31"));
    assert_eq!(state.selected_date(), Some((2025, 1, 31)));

    for (year, month, day) in [(2024, 0, 1), (2024, 13, 1), (2024, 4, 31), (2024, 4, 0)] {
        assert!(!state.set_selected_date(year, month, day));
    }
    assert_eq!(state.selected_date(), Some((2025, 1, 31)));
}

#[test]
fn calendar_time_row_shows_the_time_the_app_sets() {
    let mut tb = TestBackend::new(40, 14);
    let mut state = CalendarState::from_ym(2024, 6);
    state.set_time(9, 5);
    assert_eq!(state.selected_time(), None, "the time row is opt-in");
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    tb.assert_not_contains("09:05");

    state.with_time();
    tb.render(|ui| {
        ui.calendar(&mut state);
    });
    tb.assert_contains("09:05");
    assert_eq!(state.selected_time(), Some((9, 5)));

    state.set_time(24, 60);
    assert_eq!(state.selected_time(), Some((23, 59)));
}

// ── Tree: large and deep trees render and navigate as before ─────────────

fn tree_row(depth: usize, icon: &str, label: &str, cursor: bool) -> String {
    format!(
        "{}{}{icon}{label}",
        if cursor { "▸" } else { " " },
        "  ".repeat(depth)
    )
}

#[test]
fn tree_rows_keep_their_exact_text() {
    let mut state = TreeState::new(vec![
        TreeNode::new("root").expanded().children(vec![
            TreeNode::new("branch")
                .expanded()
                .children(vec![TreeNode::new("leaf"), TreeNode::new("twig")]),
            TreeNode::new("closed").children(vec![TreeNode::new("hidden")]),
        ]),
        TreeNode::new("tail"),
    ]);
    let mut tb = TestBackend::new(40, 10);
    tb.render_with_events(Vec::new(), 0, 1, |ui| {
        ui.tree(&mut state);
    });
    let expected = [
        tree_row(0, "▾ ", "root", true),
        tree_row(1, "▾ ", "branch", false),
        tree_row(2, "  ", "leaf", false),
        tree_row(2, "  ", "twig", false),
        tree_row(1, "▸ ", "closed", false),
        tree_row(0, "  ", "tail", false),
    ];
    for (y, row) in expected.iter().enumerate() {
        assert_eq!(tb.line(y as u32), row.trim_end(), "row {y}");
    }
    tb.assert_not_contains("hidden");

    // Keys within one frame see the tree as each earlier key left it.
    let events = EventBuilder::new()
        .key_code(KeyCode::Down) // branch
        .key_code(KeyCode::Left) // collapse branch
        .key_code(KeyCode::Down) // closed
        .key_code(KeyCode::Right) // expand closed
        .key_code(KeyCode::Down) // hidden
        .key_code(KeyCode::Down) // tail
        .key_code(KeyCode::Down) // clamped at tail
        .build();
    let mut changed = false;
    tb.render_with_events(events, 0, 1, |ui| {
        changed = ui.tree(&mut state).changed;
    });
    assert!(changed);
    assert_eq!(state.selected, 4);
    let expected = [
        tree_row(0, "▾ ", "root", false),
        tree_row(1, "▸ ", "branch", false),
        tree_row(1, "▾ ", "closed", false),
        tree_row(2, "  ", "hidden", false),
        tree_row(0, "  ", "tail", true),
    ];
    for (y, row) in expected.iter().enumerate() {
        assert_eq!(tb.line(y as u32), row.trim_end(), "row {y}");
    }
}

#[test]
fn tree_selection_is_clamped_after_a_collapse() {
    let mut state = TreeState::new(vec![
        TreeNode::new("root").expanded().children(
            (0..5)
                .map(|i| TreeNode::new(format!("child {i}")))
                .collect(),
        ),
    ]);
    state.selected = 99;
    let mut tb = TestBackend::new(40, 10);
    tb.render_with_events(Vec::new(), 0, 1, |ui| {
        ui.tree(&mut state);
    });
    assert_eq!(state.selected, 5);

    // Collapsing the root from a stale selection leaves one row.
    state.nodes[0].expanded = false;
    state.selected = 5;
    tb.render_with_events(
        EventBuilder::new().key_code(KeyCode::Down).build(),
        0,
        1,
        |ui| {
            ui.tree(&mut state);
        },
    );
    assert_eq!(state.selected, 0);
    assert_eq!(tb.line(0), tree_row(0, "▸ ", "root", true));
}

#[test]
fn directory_tree_rows_keep_their_exact_text() {
    let mut state = DirectoryTreeState::from_paths(&[
        "src/widgets/list.rs",
        "src/widgets/table.rs",
        "src/lib.rs",
        "Cargo.toml",
    ]);
    let mut tb = TestBackend::new(60, 10);
    tb.render_with_events(Vec::new(), 0, 1, |ui| {
        ui.directory_tree(&mut state);
    });
    // Children of a root that has a later sibling keep that root's guide.
    let expected = [
        "▸ ▾ src",
        "  │   ├── ▾ widgets",
        "  │   │   ├──   list.rs",
        "  │   │   └──   table.rs",
        "  │   └──   lib.rs",
        "    Cargo.toml",
    ];
    for (y, row) in expected.iter().enumerate() {
        assert_eq!(tb.line(y as u32), *row, "row {y}");
    }

    state.show_icons = false;
    let events = EventBuilder::new()
        .key_code(KeyCode::Down) // widgets
        .key_code(KeyCode::Left) // collapse widgets
        .key_code(KeyCode::Down) // lib.rs
        .build();
    tb.render_with_events(events, 0, 1, |ui| {
        ui.directory_tree(&mut state);
    });
    assert_eq!(state.selected_label(), Some("lib.rs"));
    let expected = [
        "  src",
        "  │   ├── widgets",
        "▸ │   └── lib.rs",
        "  Cargo.toml",
    ];
    for (y, row) in expected.iter().enumerate() {
        assert_eq!(tb.line(y as u32), *row, "row {y}");
    }
}

#[test]
fn large_expanded_trees_render_and_navigate() {
    // 100 expanded folders of 99 files: 10,000 visible rows.
    let folders: Vec<TreeNode> = (0..100)
        .map(|folder| {
            TreeNode::new(format!("folder-{folder:03}"))
                .expanded()
                .children(
                    (0..99)
                        .map(|file| TreeNode::new(format!("file-{folder:03}-{file:02}")))
                        .collect(),
                )
        })
        .collect();

    let mut tree = TreeState::new(folders.clone());
    let mut tb = TestBackend::new(40, 12);
    let events = EventBuilder::new()
        .key_code(KeyCode::Down)
        .key_code(KeyCode::Down)
        .build();
    tb.render_with_events(events, 0, 1, |ui| {
        ui.tree(&mut tree);
    });
    assert_eq!(tree.selected, 2);
    assert_eq!(tb.line(0), " ▾ folder-000");
    assert_eq!(tb.line(2), "▸    file-000-01");
    assert_eq!(tb.line(11), "     file-000-10");

    tree.selected = usize::MAX;
    tb.render(|ui| {
        ui.tree(&mut tree);
    });
    assert_eq!(tree.selected, 9_999);

    let mut dirs = DirectoryTreeState::new(folders);
    tb.render_with_events(
        EventBuilder::new().key_code(KeyCode::Down).build(),
        0,
        1,
        |ui| {
            ui.directory_tree(&mut dirs);
        },
    );
    assert_eq!(dirs.selected_label(), Some("file-000-00"));
    assert_eq!(tb.line(0), "  ▾ folder-000");
    assert_eq!(tb.line(1), "▸ │   ├──   file-000-00");
}

/// 100 expanded folders of 99 files: 10,000 visible rows.
fn ten_thousand_rows() -> Vec<TreeNode> {
    (0..100)
        .map(|folder| {
            TreeNode::new(format!("folder-{folder:03}"))
                .expanded()
                .children(
                    (0..99)
                        .map(|file| TreeNode::new(format!("file-{folder:03}-{file:02}")))
                        .collect(),
                )
        })
        .collect()
}

/// Every emitted row owns its text, which is one allocation once the row
/// string pool is exhausted. Nothing else may scale with the tree: labels
/// used to be copied two or three times per frame, with an indent string or
/// a guide vector per row on top.
#[test]
fn large_tree_frames_allocate_at_most_the_row_text() {
    const ROWS: usize = 10_000;
    const BUDGET: usize = ROWS + 500;

    let mut tree = TreeState::new(ten_thousand_rows());
    let mut dirs = DirectoryTreeState::new(ten_thousand_rows());
    let mut tree_tb = TestBackend::new(40, 12);
    let mut dirs_tb = TestBackend::new(40, 12);
    // Warm the per-frame buffers and the row string pool.
    for _ in 0..3 {
        tree_tb.render(|ui| {
            ui.tree(&mut tree);
        });
        dirs_tb.render(|ui| {
            ui.directory_tree(&mut dirs);
        });
    }

    let ((), tree_allocations) = allocations_during(|| {
        tree_tb.render(|ui| {
            ui.tree(&mut tree);
        });
    });
    let ((), dirs_allocations) = allocations_during(|| {
        dirs_tb.render(|ui| {
            ui.directory_tree(&mut dirs);
        });
    });
    assert!(
        tree_allocations <= BUDGET,
        "tree: {tree_allocations} allocations for {ROWS} rows"
    );
    assert!(
        dirs_allocations <= BUDGET,
        "directory_tree: {dirs_allocations} allocations for {ROWS} rows"
    );

    // Key handling walks the tree in place too.
    let keys = || {
        EventBuilder::new()
            .key_code(KeyCode::Down)
            .key_code(KeyCode::Down)
            .key_code(KeyCode::Up)
            .key_code(KeyCode::Left)
            .build()
    };
    for _ in 0..2 {
        tree_tb.render_with_events(keys(), 0, 1, |ui| {
            ui.tree(&mut tree);
        });
        dirs_tb.render_with_events(keys(), 0, 1, |ui| {
            ui.directory_tree(&mut dirs);
        });
    }
    let events = keys();
    let ((), tree_keyed) = allocations_during(|| {
        tree_tb.render_with_events(events, 0, 1, |ui| {
            ui.tree(&mut tree);
        });
    });
    let events = keys();
    let ((), dirs_keyed) = allocations_during(|| {
        dirs_tb.render_with_events(events, 0, 1, |ui| {
            ui.directory_tree(&mut dirs);
        });
    });
    assert!(
        tree_keyed <= BUDGET,
        "tree: {tree_keyed} allocations for {ROWS} rows and four keys"
    );
    assert!(
        dirs_keyed <= BUDGET,
        "directory_tree: {dirs_keyed} allocations for {ROWS} rows and four keys"
    );
    eprintln!(
        "tree = {tree_allocations} / {tree_keyed} with keys, \
         directory_tree = {dirs_allocations} / {dirs_keyed} with keys"
    );
}

/// Editing one row of a large table must not re-index or re-sort the rest.
#[test]
fn table_row_edits_do_not_rebuild_every_row() {
    let rows: Vec<Vec<String>> = (0..10_000)
        .map(|index| vec![format!("{index:05}"), format!("user {index}")])
        .collect();
    for sorted in [false, true] {
        let mut table = TableState::new(vec!["ID", "Name"], rows.clone());
        table.set_filter("user");
        if sorted {
            table.sort_by(0);
        }
        table.multi_selected.extend([3usize, 7, 9_000]);

        let (removed, allocations) = allocations_during(|| table.remove_row(5_000));
        assert_eq!(removed.map(|row| row[0].clone()), Some("05000".to_string()));
        assert!(
            allocations < 64,
            "remove_row (sorted: {sorted}): {allocations} allocations for 10,000 rows"
        );
        assert_eq!(table.visible_indices().len(), 9_999);

        let row = vec!["05000".to_string(), "user again".to_string()];
        let (inserted, allocations) = allocations_during(|| table.insert_row(5_000, row));
        assert!(inserted);
        // A sorted view re-sorts (one key buffer and one index buffer), but
        // no path touches the search text of the other rows.
        assert!(
            allocations < 64,
            "insert_row (sorted: {sorted}): {allocations} allocations for 10,000 rows"
        );
        assert_eq!(table.visible_indices().len(), 10_000);
        assert_eq!(table.multi_selected.len(), 3);
    }
}
