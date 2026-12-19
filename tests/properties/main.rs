//! Property tests, one module per former single-file test binary (#515).
//!
//! Every integration-test binary is a separate link step; these four were
//! small, so they share one. Test names keep the module
//! (`cached_region_proptest::...`), so a failure still names its area, and
//! `cargo test cached_region_proptest` still selects it.

mod cached_region_proptest;
mod color_picker_proptest;
mod form_validators_proptest;
mod key_chord_proptest;
