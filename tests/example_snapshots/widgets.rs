//! Smoke tests for the builder-widget demos (breadcrumb, gutter highlights).
//!
//! These render the same widgets used by `examples/breadcrumb_response.rs`
//! and `examples/gutter_highlights.rs` inside a `TestBackend`, so we catch
//! regressions in visual output without running the example as a process.
//! The intent is a fast, deterministic smoke check — not a pixel perfect
//! comparison (`tests/visual_snapshots.rs` covers that for high-stakes
//! baselines). The progress, split pane and gauge demos use widgets whose
//! output is asserted directly in `tests/widgets.rs`.

use slt::{GutterOpts, HighlightRange, ScrollState, TestBackend};

#[test]
fn demo_breadcrumb_renders_segments_and_separator() {
    let mut tb = TestBackend::new(60, 4);
    tb.render(|ui| {
        let _ = ui.breadcrumb(&["Home", "Projects", "v0.20.0"]);
    });
    tb.assert_contains("Home");
    tb.assert_contains("v0.20.0");
    let out = tb.to_string_trimmed();
    assert!(out.contains('›'));
}

#[test]
fn demo_gutter_highlights_render_search_navigation() {
    let mut tb = TestBackend::new(60, 12);
    let mut state = ScrollState::new();
    let lines: Vec<String> = (0..30)
        .map(|i| match i {
            5 => "ERROR upstream timeout".into(),
            12 => "ERROR database lost".into(),
            _ => format!("INFO  line {i}"),
        })
        .collect();
    state.set_highlights(&[HighlightRange::line(5), HighlightRange::line(12)]);
    tb.render(|ui| {
        let _ = ui
            .bordered(slt::Border::Rounded)
            .title("gutter_highlights")
            .p(1)
            .grow(1)
            .col(|ui| {
                let r = ui.scrollable_with_gutter(
                    &mut state,
                    GutterOpts::new(lines.len(), 8, |idx| format!("{:>3}", idx + 1)),
                    |ui, abs| {
                        if let Some(line) = lines.get(abs) {
                            ui.text(line.clone());
                        }
                    },
                );
                assert_eq!(r.total_highlights, 2);
            });
    });
    tb.assert_contains("ERROR");
    let out = tb.to_string_trimmed();
    // gutter labels: at least the first few line numbers.
    assert!(out.contains('1') && out.contains('2'));
}
