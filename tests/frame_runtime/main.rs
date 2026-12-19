//! Small end-to-end tests of the frame loop and the test harness: custom
//! backends driven through `frame()`, `TestBackend` stepping, raw-draw
//! regions across frames, the `run_*` entry-point guards, and the call-site
//! contract of `Response`.
//!
//! Each module was its own integration-test binary, and every binary is a
//! separate link step; these share one (#515). Test names keep the module
//! (`kernel_parity::...`), so a failure still names its area, and
//! `cargo test kernel_parity` still selects it.

#[path = "../support/mod.rs"]
mod support;

mod kernel_parity;
mod kernel_proptest;
mod must_use_response;
mod nested_raw_draw;
mod run_static;
mod test_backend_steps;
mod tool_call_log;
