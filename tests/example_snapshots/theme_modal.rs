//! Smoke test for the spacing scale demo.
//!
//! Renders the same UI fragment used in `examples/spacing_scale.rs` on
//! `TestBackend`, then asserts every density panel shows its label and
//! content. Subtree theme overrides, the modal focus trap and the effect of
//! the spacing scale on padding are asserted in `tests/theme_modal.rs`,
//! `tests/modal_opts.rs` and `tests/demo_interaction_regression.rs`.

#![allow(unused_must_use)]

use slt::{Border, Context, TestBackend, Theme};

// ── spacing_scale demo ──────────────────────────────────────────

fn render_spacing_scale(ui: &mut Context) {
    let _ = ui
        .bordered(Border::Rounded)
        .title("Density presets")
        .p(1)
        .grow(1)
        .col(|ui| {
            let _ = ui.container().gap(2).row(|ui| {
                density_panel(ui, "compact", Theme::compact());
                density_panel(ui, "comfortable", Theme::comfortable());
                density_panel(ui, "spacious", Theme::spacious());
            });
        });
}

fn density_panel(ui: &mut Context, label: &str, theme: Theme) {
    let _ = ui
        .container()
        .theme(theme)
        .border(Border::Rounded)
        .title(label)
        .grow(1)
        .col(|ui| {
            let _ = ui.button("Click");
            let _ = ui.code_block("hi");
        });
}

#[test]
fn demo_spacing_scale_renders_three_panels() {
    let mut tb = TestBackend::new(120, 16);
    tb.render(render_spacing_scale);
    tb.assert_contains("compact");
    tb.assert_contains("comfortable");
    tb.assert_contains("spacious");
    tb.assert_contains("Click");
}
