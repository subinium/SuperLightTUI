//! `WidthSpec` / `HeightSpec` and the enum-based `Constraints` (#237).
//!
//! Covers the public API contract of `Constraints`: variant defaults, ratio
//! resolution, min-max clamping, the 24-byte size budget, and serde
//! round-trip for every variant. Also renders the widget tree from
//! `examples/widthspec.rs` into an 80×25 `TestBackend` and asserts that each
//! variant's label is present.

use slt::{Border, Color, Constraints, HeightSpec, TestBackend, WidthSpec};

#[test]
fn test_widthspec_auto_default() {
    let c = Constraints::default();
    assert_eq!(c.width, WidthSpec::Auto);
    assert_eq!(c.height, HeightSpec::Auto);
    assert_eq!(WidthSpec::default(), WidthSpec::Auto);
    assert_eq!(HeightSpec::default(), HeightSpec::Auto);
}

/// Width the layout gives a bordered box constrained by `constraints` in a
/// terminal `area` columns wide, measured from the rendered top border.
fn rendered_box_width(area: u32, constraints: Constraints) -> usize {
    let mut tb = TestBackend::new(area, 3);
    tb.render(|ui| {
        let _ = ui
            .bordered(Border::Single)
            .constraints(constraints)
            .col(|ui| {
                ui.text("x");
            });
    });
    tb.line(0).trim_end().chars().count()
}

#[test]
fn test_widthspec_ratio_exact_third() {
    // For an area whose width is divisible by `den`, a `Ratio(num, den)`
    // produces exactly `area * num / den` columns.
    let c = Constraints::default().w_ratio(1, 3);
    assert_eq!(c.width, WidthSpec::Ratio(1, 3));
    assert_eq!(rendered_box_width(81, c), 27, "81 / 3 must be exactly 27");
    assert_eq!(
        rendered_box_width(81, Constraints::default().w_ratio(2, 3)),
        54
    );
}

#[test]
fn test_widthspec_ratio_remainder() {
    // For `area = 80, num = 1, den = 3`, floor division yields `26`
    // (80 / 3 = 26 remainder 2). The remainder is silently dropped —
    // documented behavior.
    let c = Constraints::default().w_ratio(1, 3);
    assert_eq!(rendered_box_width(80, c), 26, "floor(80 / 3) must be 26");
    assert_eq!(
        rendered_box_width(80, Constraints::default().w_ratio(2, 3)),
        53,
        "floor(160 / 3) must be 53"
    );
}

#[test]
fn test_widthspec_minmax_clamp() {
    let c = Constraints::default().min_w(20).max_w(40);
    assert_eq!(c.min_width(), Some(20));
    assert_eq!(c.max_width(), Some(40));
    // Sentinel encoding for MinMax.
    assert_eq!(c.width, WidthSpec::MinMax { min: 20, max: 40 });

    // Same for height.
    let c = Constraints::default().min_h(5).max_h(15);
    assert_eq!(c.min_height(), Some(5));
    assert_eq!(c.max_height(), Some(15));
    assert_eq!(c.height, HeightSpec::MinMax { min: 5, max: 15 });

    // Both axes on one value: neither pair disturbs the other.
    let c = Constraints::default()
        .min_w(10)
        .max_w(40)
        .min_h(5)
        .max_h(20);
    assert_eq!(c.width, WidthSpec::MinMax { min: 10, max: 40 });
    assert_eq!(c.height, HeightSpec::MinMax { min: 5, max: 20 });
    assert_eq!((c.min_width(), c.max_width()), (Some(10), Some(40)));
    assert_eq!((c.min_height(), c.max_height()), (Some(5), Some(20)));
}

#[test]
fn test_widthspec_minmax_partial() {
    // Only setting `min_w` should leave `max` as the sentinel `u32::MAX`
    // (i.e. unbounded above). The accessor still returns `None` for that side.
    let c = Constraints::default().min_w(10);
    assert_eq!(c.min_width(), Some(10));
    assert_eq!(c.max_width(), None);

    let c = Constraints::default().max_w(50);
    assert_eq!(c.min_width(), None);
    assert_eq!(c.max_width(), Some(50));
}

#[test]
fn test_widthspec_fixed_returns_min_and_max() {
    // `Fixed(n)` must report `Some(n)` for both min and max accessors —
    // it is semantically equivalent to `MinMax { n, n }` on the layout side.
    let c = Constraints::default().w(20).h(10);
    assert_eq!(c.width, WidthSpec::Fixed(20));
    assert_eq!(c.min_width(), Some(20));
    assert_eq!(c.max_width(), Some(20));
    assert_eq!(c.height, HeightSpec::Fixed(10));
    assert_eq!(c.min_height(), Some(10));
    assert_eq!(c.max_height(), Some(10));
}

#[test]
fn test_widthspec_pct_returns_none_for_min_max() {
    // `Pct` and `Ratio` are unresolved at construction time. The min/max
    // accessors return `None` until layout time substitutes a concrete
    // `Fixed` value.
    let c = Constraints::default().w_pct(50);
    assert_eq!(c.width, WidthSpec::Pct(50));
    assert_eq!(c.min_width(), None);
    assert_eq!(c.max_width(), None);
    assert_eq!(c.width_pct(), Some(50));

    let c = Constraints::default().w_ratio(1, 3);
    assert_eq!(c.min_width(), None);
    assert_eq!(c.max_width(), None);
}

#[test]
fn test_constraints_size_24_bytes() {
    // Hard regression guard. The unified design exists to hit 24 bytes;
    // any future variant that grows the largest variant past 12 bytes
    // breaks every layout-state cache footprint promise.
    assert_eq!(std::mem::size_of::<Constraints>(), 24);
    assert_eq!(std::mem::size_of::<WidthSpec>(), 12);
    assert_eq!(std::mem::size_of::<HeightSpec>(), 12);
}

#[test]
fn test_imperative_setters_round_trip() {
    let mut c = Constraints::default();
    c.set_min_width(Some(10));
    c.set_max_width(Some(40));
    assert_eq!(c.min_width(), Some(10));
    assert_eq!(c.max_width(), Some(40));

    // Clearing both sides should collapse back to Auto.
    c.set_min_width(None);
    c.set_max_width(None);
    assert_eq!(c.width, WidthSpec::Auto);

    c.set_width_pct(Some(75));
    assert_eq!(c.width, WidthSpec::Pct(75));
    c.set_width_pct(None);
    assert_eq!(c.width, WidthSpec::Auto);
}

#[test]
fn test_h_ratio_h_minmax_builders() {
    let c = Constraints::default().h_ratio(2, 3).w_minmax(5, 25);
    assert_eq!(c.height, HeightSpec::Ratio(2, 3));
    assert_eq!(c.width, WidthSpec::MinMax { min: 5, max: 25 });
}

// ---------------------------------------------------------------------------
// Rendered showcase: the widget tree from `examples/widthspec.rs`
// ---------------------------------------------------------------------------

#[test]
fn widthspec_demo_renders_all_five_variants() {
    let mut tb = TestBackend::new(80, 25);

    tb.render(|ui| {
        let _ = ui
            .bordered(Border::Rounded)
            .title("WidthSpec showcase")
            .p(1)
            .col(|ui| {
                ui.text("All five WidthSpec variants below.")
                    .fg(Color::Cyan)
                    .bold();

                let _ = ui.container().gap(1).row(|ui| {
                    ui.text("Fixed(20)");
                    let _ = ui
                        .bordered(Border::Single)
                        .constraints(Constraints::default().w(20))
                        .col(|ui| {
                            ui.text("Fixed20").fg(Color::Yellow);
                        });
                });

                let _ = ui.container().gap(1).row(|ui| {
                    ui.text("Pct(50)");
                    let _ = ui
                        .bordered(Border::Single)
                        .constraints(Constraints::default().w_pct(50))
                        .col(|ui| {
                            ui.text("Pct50").fg(Color::Green);
                        });
                });

                let _ = ui.container().gap(1).row(|ui| {
                    ui.text("Ratio(1,3)");
                    let _ = ui
                        .bordered(Border::Single)
                        .constraints(Constraints::default().w_ratio(1, 3))
                        .col(|ui| {
                            ui.text("Ratio13").fg(Color::Magenta);
                        });
                });

                let _ = ui.container().gap(1).row(|ui| {
                    ui.text("MinMax(10,30)");
                    let _ = ui
                        .bordered(Border::Single)
                        .constraints(Constraints::default().w_minmax(10, 30))
                        .col(|ui| {
                            ui.text("MinMax").fg(Color::Blue);
                        });
                });

                let _ = ui.container().gap(1).row(|ui| {
                    ui.text("Auto");
                    let _ = ui.bordered(Border::Single).col(|ui| {
                        ui.text("AutoVar").fg(Color::White);
                    });
                });
            });
    });

    let output = tb.to_string_trimmed();
    println!("{output}");

    // Title and labels.
    tb.assert_contains("WidthSpec showcase");
    tb.assert_contains("Fixed(20)");
    tb.assert_contains("Pct(50)");
    tb.assert_contains("Ratio(1,3)");
    tb.assert_contains("MinMax(10,30)");
    tb.assert_contains("Auto");

    // Each variant's interior text marker.
    tb.assert_contains("Fixed20");
    tb.assert_contains("Pct50");
    tb.assert_contains("Ratio13");
    tb.assert_contains("MinMax");
    tb.assert_contains("AutoVar");
}

#[test]
fn widthspec_min_max_accessors_match_construction() {
    // Sanity: builder methods round-trip through the public accessors
    // exactly the way the demo relies on.
    let c = Constraints::default().w_minmax(10, 30);
    assert_eq!(c.min_width(), Some(10));
    assert_eq!(c.max_width(), Some(30));

    let c = Constraints::default().w(20);
    assert_eq!(c.min_width(), Some(20));
    assert_eq!(c.max_width(), Some(20));
}

#[cfg(feature = "serde")]
mod serde_roundtrip {
    use super::*;

    fn roundtrip_w(spec: WidthSpec) {
        let json = serde_json::to_string(&spec).expect("serialize");
        let back: WidthSpec = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, spec, "WidthSpec serde round-trip failed: {json}");
    }

    fn roundtrip_h(spec: HeightSpec) {
        let json = serde_json::to_string(&spec).expect("serialize");
        let back: HeightSpec = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, spec, "HeightSpec serde round-trip failed: {json}");
    }

    #[test]
    fn test_serde_widthspec_all_variants() {
        roundtrip_w(WidthSpec::Auto);
        roundtrip_w(WidthSpec::Fixed(42));
        roundtrip_w(WidthSpec::Pct(75));
        roundtrip_w(WidthSpec::Ratio(2, 5));
        roundtrip_w(WidthSpec::MinMax { min: 10, max: 100 });
    }

    #[test]
    fn test_serde_heightspec_all_variants() {
        roundtrip_h(HeightSpec::Auto);
        roundtrip_h(HeightSpec::Fixed(20));
        roundtrip_h(HeightSpec::Pct(50));
        roundtrip_h(HeightSpec::Ratio(1, 3));
        roundtrip_h(HeightSpec::MinMax { min: 5, max: 25 });
    }

    #[test]
    fn test_serde_constraints_round_trip() {
        let c = Constraints::default().w_ratio(1, 3).min_h(5).max_h(20);
        let json = serde_json::to_string(&c).expect("serialize");
        let back: Constraints = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, c);
    }
}

/// Constraints are assembled from independent builder calls, so `min` can end
/// up above `max` (`.min_w(30).max_w(ui.width() / 2)` on a narrow terminal).
/// The layout kernel used `u32::clamp`, which panics on an inverted range in
/// release builds too. The upper bound wins.
#[test]
fn inverted_min_max_constraints_lay_out_instead_of_panicking() {
    let mut tb = TestBackend::new(40, 12);
    tb.render(|ui| {
        let _ = ui.container().min_w(20).max_w(10).col(|ui| {
            ui.text("a");
        });
        let _ = ui.container().w(10).max_w(5).col(|ui| {
            ui.text("b");
        });
        let _ = ui.container().h(3).min_h(5).col(|ui| {
            ui.text("c");
        });
        let _ = ui.container().min_h(6).max_h(2).col(|ui| {
            ui.text("d");
        });
        ui.text("e").w(10).min_w(20);
        ui.text("wrapped text that needs more than one line")
            .wrap()
            .min_h(4)
            .max_h(1);
        let narrow = ui.width() / 8;
        let _ = ui.container().min_w(30).max_w(narrow).row(|ui| {
            ui.text("f");
        });
    });
    for label in ["a", "b", "c", "d", "e", "f"] {
        tb.assert_contains(label);
    }
}

/// The upper bound wins when the pair is inverted.
#[test]
fn inverted_width_constraint_resolves_to_the_upper_bound() {
    let mut tb = TestBackend::new(40, 5);
    tb.render(|ui| {
        let _ = ui
            .container()
            .border(Border::Single)
            .min_w(20)
            .max_w(10)
            .col(|ui| {
                ui.text("x");
            });
    });
    let top = tb.line(0);
    assert_eq!(top.trim_end().chars().count(), 10, "{top:?}");
}
