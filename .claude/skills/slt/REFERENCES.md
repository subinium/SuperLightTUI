# SLT References

Targets SLT v0.27.1.

Load this when the user asks about feature flags, version-specific APIs, or doc locations.

## Feature matrix (from `Cargo.toml`)

| Feature | Default? | Purpose | APIs / capabilities enabled |
|---|---|---|---|
| `crossterm` | yes | Terminal backend | `slt::run`, `slt::run_with`, `slt::run_inline`, `slt::run_static`, `detect_color_scheme`, `read_clipboard`. Mouse on by default (`MouseMode::Drag`, `Click` over SSH/mosh); hover needs `RunConfig::default().mouse_mode(MouseMode::Hover)` |
| `bidi` | yes | UAX #9 text reordering | correct RTL and mixed-direction buffer rendering |
| `async` | no | Tokio integration | `slt::run_async` (channel-based message pump) |
| `serde` | no | Serialize/Deserialize | derives on `Style`, `Color`, `Theme`, layout types |
| `theme-watch` | no | TOML hot reload | `ThemeWatcher`; enables `serde` and `notify` |
| `image` | no | Image loading helpers | `ui.image(...)` halfblock/kitty/sixel decode paths |
| `qrcode` | no | QR widget | `ui.qr_code(...)` |
| `syntax-rust` / `syntax-python` / `syntax-javascript` / `syntax-typescript` / `syntax-go` / `syntax-bash` / `syntax-json` / `syntax-toml` / `syntax-c` / `syntax-cpp` / `syntax-java` / `syntax-ruby` / `syntax-css` / `syntax-html` / `syntax-yaml` | no | Per-language tree-sitter grammars | `ui.code_block(code, "rust")` etc. |
| `syntax` | no | All `syntax-*` combined | every language above |
| `kitty-compress` | no | zlib-compressed kitty protocol | larger images, smaller payloads |
| `ratatui` | no | ratatui widget bridge (`ratatui-core` 0.1, no backend) | `ContainerBuilder::ratatui` / `ratatui_widget`, `From` conversions for `Color` / `Modifiers` / `Style`; not in `full` |
| `full` | no | crossterm+async+serde+theme-watch+image+qrcode+kitty-compress+bidi | development / demos only; excludes syntax grammars |

## Runtime defaults that change behavior

- **Mouse is on by default, hover is opt-in.** `RunConfig::default()` resolves to `MouseMode::Drag` locally and `MouseMode::Click` over SSH/mosh, so `clicked` / `right_clicked` / `double_clicked` / `scroll_delta` and (locally) scrollbar and split-pane drags fire with plain `slt::run`. `hovered`, group hover and tooltips need `slt::run_with(RunConfig::default().mouse_mode(MouseMode::Hover), ...)`. `MouseMode::Off` keeps native terminal selection.
- **Focused inputs own their keys.** `ui.key('q')` / `ui.shortcut(..)` skip the keys a focused `text_input` / `textarea` edits with, in any call order; use `ui.raw_key(c)` to see every press. A `textarea` also owns Enter / Up / Down (even one row high); a prompt above a list is a `text_input`, `TextInputState::new().inline(true)` for one borderless row.
- **`ui.modal` traps focus (since 0.26).** It equals `modal_with(ModalOpts::default(), ..)`; `ModalOpts::new().tab_trap(false)` opts out.
- **`RunConfig::handle_ctrl_c(true)`** is the default; pass `false` to receive Ctrl-C yourself.

## v0.27.1 additions

- `TextInputState::inline(bool)` builder / `inline: bool` field — `text_input` as one borderless, padding-free row (fzf-style `> query` prompt); same editing and key ownership as the boxed input. `src/widgets/text_input.rs`, recipe `docs/reference/widgets.md#inline-text-input`.
- `MultiSelectState::max_visible(rows)` — draw a window of `rows` options that follows the cursor, plus a dim `first-last / total` line. `src/widgets/selection.rs`.
- `FilePickerState::background_scan(bool)` — `file_picker` reads directories on a worker thread and shows `(loading)` meanwhile; `refresh()` / `try_refresh()` stay synchronous. `src/widgets/collections.rs`.
- Frame-clock time (#508): `Context::time() -> Duration` (since the first frame, read once per frame). `Duration` twins of the tick-count animations: `Tween::over(from, to, d)`, `Keyframes::over(d)`, `Sequence::then_over(from, to, d, easing)`, `Stagger::over(from, to, d).delay_for(d)`, sampled with `value_at(ui.time())` / `reset_at(..)` / `Stagger::is_all_done_at(..)`; `Spring::tick_at(ui.time())` steps once per 16 ms. `Context::notify_for(msg, level, d)` and `Context::key_chord_within(seq, d)`. `src/anim.rs`, `src/context/runtime.rs`, `src/context/widgets/commanding.rs`.
- `ThemeWatcher::last_error() -> Option<&ThemeLoadError>` — why the watched file is not the theme in use; `poll()` no longer prints to stderr. `src/style/theme_io.rs`.
- `Event::key_code_release(KeyCode)` / `EventBuilder::key_code_release(KeyCode)` — release of any key, matched by `ui.key_code_release(code)`. `src/event.rs`, `src/test_utils.rs`.
- Behavior: a frame that changes nothing writes 0 bytes (no synchronized-output pair), also with `idle_redraw(true)`; an external `SIGTSTP` suspends between frames like Ctrl+Z; an open `select` dropdown and `command_palette` scroll to keep the selection visible (wheel moves it, click picks the row under the pointer).

## v0.24 / v0.25 additions

- `ScrollState::follow_focus: bool` (public field, default `true`) — scroll containers reveal the focused child, including nested axes and modal forms. Set `false` for app-controlled scrolling. `src/widgets/collections.rs`.
- `Context::form_field_response(&mut FormField) -> FormFieldResponse` — `{ response, input, layout_rect: Option<Rect> }`, `Deref<Target = Response>`. `form_field` stays chainable. `src/context/widgets/text_input.rs`, `src/widgets/text_input.rs`.
- `Context::focused_layout_rect() -> Option<Rect>` and `Context::measured_layout_rect(name) -> Option<Rect>` — previous-frame full border box before scroll/clip. `Response.rect` stays the clipped hit rect. `src/context/helpers.rs`.
- `TestBackend::has_pending_input()` / `AppState::has_pending_input()` — input queued behind a Tab group for the next frame.
- `TestBackend::advance_time(Duration)` — deterministic headless clock (ticks now advance per frame).
- `Context::try_canvas(w, h, draw) -> Result<Response, CanvasError>`, `Context::canvas_with(&mut CanvasContext, draw)` — bounded / reusable canvas storage.
- Browser runtime: `crates/slt-wasm` with `WasmOptions`; see `docs/guide/10-browser.md`.

## v0.20 API surface (highlights AI agents miss)

These shipped in v0.20 and are NOT in older docs. Every entry verified against `src/`.

### Builders (Rule 1)
- `ui.gauge(ratio: f64) -> Gauge<'_>` — `.label(s).width(n).color(c).show() -> GaugeResponse`. See `src/context/widgets/feedback/gauge.rs`.
- `ui.line_gauge(ratio: f64) -> LineGauge<'_>` — `.label(s).filled(c).empty(c).width(n).show()`. See `src/context/widgets/feedback/gauge.rs`.
- `ui.breadcrumb(&[&str]) -> Breadcrumb<'_>` — `.separator(s).color(c).show() -> BreadcrumbResponse`. See `src/context/widgets/display/status.rs`.

### Opts struct (Rule 3)
- `ui.scrollable_with_gutter(&mut ScrollState, GutterOpts<G>, body)` — `context/widgets/layout/gutter.rs:115`
- `GutterOpts::line_numbers(total, viewport)` — 90% case smart constructor
- `GutterOpts::new(total, viewport, |i| label)` — custom labels
- `HighlightRange::line(i)` / `::span(start, len)` — replaces v0.19 `::single`

### Split panes
- `ui.split_pane(&mut SplitPaneState, left, right) -> SplitPaneResponse` — horizontal split, draggable
- `ui.vsplit_pane(&mut SplitPaneState, top, bottom) -> SplitPaneResponse` — vertical split
- `SplitPaneState::new(0.5)`, `.with_min_ratio(0.2)`

### Hooks
- `ui.use_state(\|\| init)` — order-based, see `src/context/runtime.rs`
- `ui.use_state_keyed("id", \|\| init)` — `&'static str` or runtime `String` id, safe in `if`/loops
- `ui.use_state_keyed_default::<T>("id")` — same, `T: Default`
- `use_state_named*` — deprecated in 0.26; shares the keyed slot map
- `StateHandle<T>` — alias of the `State<T>` hook handle; `use slt::prelude::*;` imports both
- `ui.use_memo(&deps, \|d\| compute(d))` — cached compute
- `ui.use_effect(\|d\| { ... }, &deps)` — side effect on deps change
- `ui.provide(value, \|ui\| ...)` — typed scoped injection
- `ui.use_context::<T>()` — panics if missing
- `ui.try_use_context::<T>()` — `Option<&T>`

### Animation shorthand (v0.20)
- `ui.animate_value("id", target, duration_ticks) -> f64` — see `src/context/runtime.rs`
- `ui.animate_bool("id", value) -> f64` — eased 0..1 toggle

### Response signal fields (v0.20)
`Response { clicked, right_clicked, hovered, changed, focused, gained_focus, lost_focus, double_clicked, submitted, scroll_delta, rect }`.
- `Response::on_hover(ui, "tooltip text")` — chained tooltip; see `src/context/state.rs`
- `Response::on_hover_ui(ui, |ui| { ... })` — chained tooltip with custom body

### Theme additions (v0.20)
- `Theme::compact()` / `Theme::comfortable()` / `Theme::spacious()` — density variants of dark
- `Theme::with_spacing(spacing)` — override Spacing on any theme
- `ContainerBuilder::theme(theme)` — per-subtree theme override (no ambient state)
- `Theme::builder()` / `Theme::builder_from(base) -> ThemeBuilder` — `const fn` since v0.19.2

### Layout / DX (v0.20)
- `ContainerBuilder::fill()` — equivalent to `.grow(1)`, more readable
- `Rect::center_in(outer)`, `center_horizontally_in`, `center_vertically_in` — `src/rect.rs`
- `Context::modal_with(slt::ModalOpts::new().anchor(Anchor::TopRight).offset(2, 1), \|ui\| ...)` — anchored, focus-trapped modal (plain `modal` traps too)
- `Context::popover(rect, Placement::Below, \|ui\| ...)`, `context_menu(&mut MenuState, &resp)`, `menu_bar(&mut MenuBarState)` — anchored popovers and menus
- `Context::disabled(cond, \|ui\| ...)` and `ContainerBuilder::{hover_bg, focus_bg, focus_within_border_fg, active_bg}` — disabled widgets and CSS-like state styles
- `Context::static_log(...)` / `take_static_log()` — for `slt::run_static` scrollback

### Keymap (v0.20)
- `WidgetKeyHelp` trait — implement on a state type to publish keybindings
- `Context::publish_keymap(...)` / `published_keymaps()` — collect + render help
- `Context::keymap_help_overlay(open: bool)` — auto-rendered overlay
- `RunConfig::handle_ctrl_c(bool)` — opt-out of auto Ctrl-C quit

### Accessibility (v0.26)
- `RunConfig::accessible(bool)` / `SLT_ACCESSIBLE=1` — linear prompt mode for screen readers (no screen takeover; widgets become sequential prompts). Explicit call wins over the env var
- `ui.a11y_label("Email")` — accessible name of the next widget; `ui.is_accessible()` — hide visual-only hints
- Details: `docs/guide/11-terminal-compatibility.md#accessibility`

### Idle frame skipping (v0.26)
- `RunConfig::idle_redraw(false)` — opt-in: idle ticks render no frame (default `true` redraws every tick; since 0.27.1 a redraw that changes nothing writes no bytes either)
- `ui.request_frame()` / `ui.request_frame_after(Duration)` — ask for the next frame when showing the clock, cross-thread state or a hand-rolled `ui.tick()` animation; built-in animations, spinners, toasts, timers and tooltips request their own
- Details: `docs/internals/performance.md#idle-cost`

### Testing (v0.20)
- `TestBackend::new(w, h).record_frames()` + `tb.frames()[i]` — frame history
- `tb.step(events, &mut app).press(KeyCode::Tab, &mut app).type_text("hi", &mut app)` (v0.26) — one `FnMut` over plain `&mut` state drives the sequence; focus is kept (as in `run_with_events`, which no longer resets it). `EventBuilder::hover(x, y)` for hover
- `tb.sequence().tick(\|ui\| ..).key(KeyCode::Esc, \|ui\| ..).type_string("hi", \|ui\| ..).run()` — every step takes its own render closure
- `Buffer::snapshot_format()` — readable snapshot dump
- `tb.assert_not_contains(s)`, `assert_line_not_contains`, `assert_empty_line(y)`, `assert_style_at(x, y, style)`

## v0.20 removed APIs (do NOT use)

These were either v0.19 preview or pre-1.0 mistakes consolidated by the v0.20 API consistency pass. AI training data may suggest them — don't.

| Removed | Replacement |
|---|---|
| `gauge_w(r, w)` | `gauge(r).width(w)` |
| `gauge_colored(r, c)` | `gauge(r).color(c)` |
| `line_gauge_with(r, opts)` | `line_gauge(r).<chain>` |
| `breadcrumb_sep(b, s)` | `breadcrumb(b).separator(s)` |
| `breadcrumb_response(b)` / `breadcrumb_response_with(b, s)` | `breadcrumb(b).show()` (returns `BreadcrumbResponse`) |
| `LineGaugeOpts` | `LineGauge<'_>` builder |
| `HighlightRange::single(i)` | `HighlightRange::line(i)` |
| `label_owned(s)` | `label(s)` (accepts `impl Into<String>`) |

## Doc pointers (cross-check before relying on)

These docs are maintained for the current release, but source and compile-tested examples remain authoritative.

- `docs/reference/complete-reference.md` — broad single-file reference.
- `docs/reference/widgets.md` — categorized widget and state reference.
- `docs/reference/state.md` — method-level state reference.
- `docs/guide/02-state.md` — current. App state vs hooks, and the previous-frame rule (`Response.rect` timing).
- `docs/guide/03-patterns.md` — current. `provide`/`use_context`/`use_state_keyed`/`with_if` covered.

- `docs/guide/01-quick-start.md` — current.
- `docs/reference/cookbook.md` — composition recipes; run through `cookbook_tour`.
- `docs/guide/06-theming.md` — current. `ThemeBuilder` `const fn` since v0.19.2; TOML theme files and `ThemeWatcher` hot reload (`#theme-files-and-hot-reload`).
- `docs/guide/08-testing.md` — covers the EventBuilder wrappers (v0.19.1, `key_code_release` in 0.27.1). Read alongside `tests/example_snapshots/testing_report.rs` for the `record_frames` / `sequence` helpers.
- `docs/guide/07-animation.md` — current. `#frames-or-time` covers tick-count vs `Duration` animations (0.27.1).
- `docs/reference/ai-guide.md` — concise overview, current.
- `docs/guide/09-runtime-modes.md` — `run` / `run_inline` / `run_static` and `RunConfig`.
- `docs/internals/custom-backends.md` — `Backend`, `AppState`, `frame()` low-level paths.
- `docs/internals/architecture.md` — render pipeline.
- `docs/reference/debugging.md` — F12 layout overlay, debug flags.
- `docs/reference/migration.md` — version-by-version public API migration guide.
- `docs/llms.txt` — short coding-agent index.
- `docs/internals/rustdoc-guide.md` — current. Doctest standards.
- `docs/internals/design-principles.md` — current. North-star, audit matrix, the 5 API review rules (`#api-review-rules`) and the naming micro-tier rubric (`#naming-conventions`) this skill encodes.

**Authoritative when docs disagree**: source code (`src/lib.rs` re-exports, `src/context/widgets/` signatures), compile-checked `examples/*.rs` demos, `tests/*.rs` regression tests.

## Examples (`examples/` — 67 Rust files, 33 Cargo-listed targets)

The skill's `SKILL.md` lists the canonical reference example for each domain. Highlights:
- **Feature demos**: `widgets_tour.rs` (target `widgets_tour`, tabbed over every single-feature demo such as `gauge.rs`, `modal_trap.rs`, `named_focus.rs`), `dx_shortcuts.rs` (on_hover/animate_bool/fill), `feature_showcase.rs` (target `feature_showcase`, the same features on one screen).
- **Cookbook recipes**: `cookbook_login.rs`, `cookbook_table.rs`, `cookbook_modal_toast.rs`, `cookbook_dashboard.rs`, `cookbook_file_picker.rs`, `cookbook_tour.rs`
- **Composition**: `demo_website.rs` (provide/use_context), `tests/context_provider.rs` (8 unit tests)
- **CJK / wide chars**: `demo_cjk.rs`
- **All charts**: `demo_infoviz.rs`

## Release / deployment

`AGENTS.md` at project root has the full 8-step checklist. Short:

Local PRE-CI → branch `release/vX.Y.Z` → atomic commit → push → PR → wait CI → merge (squash) → pull main → tag → push tag → wait `release.yml` → verify `gh release view` + crates.io + docs.rs → announce.

## MSRV

Rust 1.88. Verify with `cargo +1.88 check -p superlighttui --features async,serde` and the matching all-features Clippy gate.

## Supported targets

- Native: macOS, Linux, Windows (terminal backend via `crossterm`)
- WASM: `wasm32-unknown-unknown` via `crates/slt-wasm` (no `crossterm`)
