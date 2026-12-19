//! The two pieces that keep a textarea keystroke from costing the whole
//! document: the soft-wrap layout cache ([`TextareaWrapCache`]) and the
//! touched-rows baseline behind `Response::changed` ([`EditBaseline`]).

use super::*;
use proptest::prelude::*;
use std::cell::Cell;

fn rows(count: usize) -> Vec<String> {
    (0..count)
        .map(|row| format!("row {row} with enough text to wrap"))
        .collect()
}

fn key(width: u32) -> WrapKey {
    WrapKey::new(width, 0)
}

/// Refresh `cache` and return how many rows were laid out for it.
fn refresh_counting(cache: &mut TextareaWrapCache, lines: &[String], width: u32) -> usize {
    let wrapped = Cell::new(0);
    let wrap = |rows: &[String]| {
        wrapped.set(wrapped.get() + rows.len());
        crate::context::textarea_build_visual_lines(rows, width)
    };
    cache.refresh(lines, key(width), &wrap);
    cache.assert_describes(lines, &|rows: &[String]| {
        crate::context::textarea_build_visual_lines(rows, width)
    });
    wrapped.get()
}

#[test]
fn wrap_cache_lays_out_only_the_rows_that_changed() {
    let mut lines = rows(1_000);
    let mut cache = TextareaWrapCache::default();
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 1_000);
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 0);

    // One row edited in place, whoever did it.
    lines[400].push_str(" and more");
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 1);
    // Same byte length, different content.
    lines[0] = lines[0].to_uppercase();
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 1);

    // Rows inserted and removed shift the layout after them.
    lines.insert(500, "inserted".to_string());
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 1);
    lines.remove(10);
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 0);
    lines.splice(20..23, ["a".to_string(), String::new()]);
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 2);
    lines.push(String::new());
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 1);
    lines.truncate(3);
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 0);
    lines.clear();
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 0);
    lines = rows(4);
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 4);

    // Growing back keeps the four rows the cache already describes.
    let mut lines = rows(1_000);
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 996);
    // Two edits far apart are one window: the rows between them are laid
    // out again, the rows outside are not.
    lines[100].push('x');
    lines[110].push('y');
    assert_eq!(refresh_counting(&mut cache, &lines, 10), 11);

    // Anything else the layout depends on lays everything out.
    assert_eq!(refresh_counting(&mut cache, &lines, 11), 1_000);
    let wrapped = Cell::new(0);
    cache.refresh(&lines, WrapKey::new(11, 4), &|rows: &[String]| {
        wrapped.set(wrapped.get() + rows.len());
        crate::context::textarea_build_visual_lines(rows, 11)
    });
    assert_eq!(wrapped.get(), 1_000);
}

#[derive(Debug, Clone)]
enum RowOp {
    Set(usize, String),
    Insert(usize, String),
    Remove(usize),
    Append(usize, String),
    Truncate(usize),
    Width(u32),
}

fn row_text() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        proptest::sample::select(vec!['a', 'b', ' ', '\u{d55c}', '\u{301}', '\t']),
        0..9,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

fn row_op() -> impl Strategy<Value = RowOp> {
    prop_oneof![
        (any::<usize>(), row_text()).prop_map(|(row, text)| RowOp::Set(row, text)),
        (any::<usize>(), row_text()).prop_map(|(row, text)| RowOp::Insert(row, text)),
        any::<usize>().prop_map(RowOp::Remove),
        (any::<usize>(), row_text()).prop_map(|(row, text)| RowOp::Append(row, text)),
        any::<usize>().prop_map(RowOp::Truncate),
        (1u32..6).prop_map(RowOp::Width),
    ]
}

/// Apply `op`, announcing the rows it rewrites to `baseline` first.
fn apply(lines: &mut Vec<String>, op: &RowOp, baseline: &mut EditBaseline) {
    match op {
        RowOp::Set(row, text) if !lines.is_empty() => {
            let row = row % lines.len();
            baseline.touch(lines, row..row + 1);
            lines[row].clone_from(text);
        }
        RowOp::Insert(row, text) => {
            let row = row % (lines.len() + 1);
            baseline.touch(lines, row..row);
            lines.insert(row, text.clone());
        }
        RowOp::Remove(row) if !lines.is_empty() => {
            let row = row % lines.len();
            baseline.touch(lines, row..row + 1);
            lines.remove(row);
        }
        RowOp::Append(row, text) if !lines.is_empty() => {
            let row = row % lines.len();
            baseline.touch(lines, row..row + 1);
            lines[row].push_str(text);
        }
        RowOp::Truncate(len) => {
            let len = len % (lines.len() + 1);
            baseline.touch(lines, len..lines.len());
            lines.truncate(len);
        }
        _ => {}
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// However the rows change between refreshes, the patched layout is the
    /// layout a fresh cache builds.
    #[test]
    fn wrap_cache_matches_a_fresh_layout_after_any_change(
        initial in proptest::collection::vec(row_text(), 0..8),
        script in proptest::collection::vec(proptest::collection::vec(row_op(), 0..4), 0..12),
    ) {
        let mut lines = initial;
        let mut width = 3;
        let mut cache = TextareaWrapCache::default();
        refresh_counting(&mut cache, &lines, width);
        for batch in &script {
            for op in batch {
                if let RowOp::Width(w) = op {
                    width = *w;
                }
                apply(&mut lines, op, &mut EditBaseline::default());
            }
            // `refresh_counting` checks the result against a fresh layout.
            refresh_counting(&mut cache, &lines, width);
        }
    }

    /// The baseline answers "did the text change?" exactly, from the rows
    /// the edits announced.
    #[test]
    fn baseline_reports_the_net_change_of_a_batch(
        initial in proptest::collection::vec(row_text(), 0..8),
        script in proptest::collection::vec(proptest::collection::vec(row_op(), 0..5), 0..8),
    ) {
        let mut lines = initial;
        let mut baseline = EditBaseline::default();
        for batch in &script {
            let before = lines.clone();
            baseline.begin();
            for op in batch {
                apply(&mut lines, op, &mut baseline);
            }
            prop_assert_eq!(baseline.finish(&lines), lines != before, "batch {:?}", batch);
        }
    }
}

#[test]
fn baseline_copies_the_touched_rows_only() {
    let mut lines = rows(1_000);
    let mut baseline = EditBaseline::default();

    // Outside a batch nothing is recorded.
    baseline.touch(&lines, 0..1_000);
    assert!(baseline.window.is_none());
    assert!(!baseline.finish(&lines));

    baseline.begin();
    baseline.touch(&lines, 500..501);
    lines[500].push('x');
    baseline.touch(&lines, 500..501);
    lines[500].push('y');
    // A row joined into its neighbour, then one inserted further down.
    baseline.touch(&lines, 499..501);
    let joined = lines.remove(500);
    lines[499].push_str(&joined);
    baseline.touch(&lines, 503..503);
    lines.insert(503, "new".to_string());
    let window = baseline.window.as_ref().expect("edits were announced");
    assert_eq!((window.top, window.bottom), (499, 496));
    assert_eq!(window.before.len(), 5);
    assert!(baseline.finish(&lines));

    // An edit that is taken back within the batch is not a change.
    baseline.begin();
    baseline.touch(&lines, 7..8);
    lines[7].push('x');
    baseline.touch(&lines, 7..8);
    lines[7].pop();
    assert!(!baseline.finish(&lines));
    assert!(baseline.window.is_none());
}

/// `insert_text` under a length limit, with every count taken from the
/// segmenter: what the shortcuts for ASCII rows and for a distant limit
/// must reproduce.
fn insert_by_segmenting(state: &mut TextareaState, text: &str) -> bool {
    let row = state.cursor_row;
    let line = &state.lines[row];
    let byte = line
        .grapheme_indices(true)
        .nth(state.cursor_col)
        .map_or(line.len(), |(byte, _)| byte);
    let clusters = |text: &str| text.graphemes(true).count();
    let others = state.lines.iter().map(|line| clusters(line)).sum::<usize>() - clusters(line)
        + (state.lines.len() - 1);
    let junction = usize::from(line[..byte].ends_with('\r') && text.starts_with('\n'));
    let max = state
        .max_length
        .map(|max| max.saturating_sub(others).saturating_sub(junction));
    let Some((result, _)) = prepare_text_insert(line, byte, text, max) else {
        return false;
    };
    state
        .lines
        .splice(row..=row, result.split('\n').map(str::to_owned));
    true
}

/// Rows whose clusters join across an insertion point: combining marks,
/// ZWJ sequences, and a CR that an inserted LF would merge with.
fn joining_text() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        proptest::sample::select(vec![
            'a',
            ' ',
            '\r',
            '\u{d55c}',
            '\u{301}',
            '\u{200d}',
            '\u{1f468}',
        ]),
        0..7,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    /// The length limit admits and cuts exactly what counting every cluster
    /// of the document would.
    #[test]
    fn length_limit_matches_counting_every_cluster(
        initial in proptest::collection::vec(joining_text(), 1..6),
        position in (any::<usize>(), any::<usize>()),
        inserted in proptest::collection::vec(joining_text(), 1..4),
        slack in 0usize..60,
    ) {
        let text = inserted.join("\n");
        let mut state = TextareaState::new();
        state.lines = initial;
        state.cursor_row = position.0 % state.lines.len();
        state.cursor_col = position.1 % (state.lines[state.cursor_row].graphemes(true).count() + 1);
        let segmented: usize = state
            .lines
            .iter()
            .map(|line| line.graphemes(true).count())
            .sum::<usize>()
            + state.lines.len()
            - 1;
        prop_assert_eq!(state.grapheme_len(), segmented);
        // From limits the text already exceeds to limits no insert reaches.
        state.max_length = Some((segmented + slack).saturating_sub(8));

        let mut expected = state.clone();
        let inserted = insert_by_segmenting(&mut expected, &text);
        prop_assert_eq!(state.insert_text(&text, false), inserted);
        prop_assert_eq!(&state.lines, &expected.lines);
    }
}
