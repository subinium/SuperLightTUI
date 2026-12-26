# Changelog

## [Unreleased]

## [0.27.2] - 2026-12-26

### Fixed

- `accordion` opens and closes on a mouse click on its header again; since
  0.26.0 only the keyboard toggled it (#519). For the same reason, `alert`
  (including its `[×]`), the value row of `stat_trend` and the code lines of
  `code_block` did not report `clicked`. Thanks to @pishleback for the report.

### Docs

- The terminal compatibility guide shows how to get Kitty graphics in
  Alacritty on Linux through the third-party wrapper termimg, and when
  `SLT_FORCE_TERMINAL_QUERIES=1` is needed with it (#500).

## [0.27.1] - 2026-12-19

### Added

- `TextInputState::new().inline(true)` draws `text_input` as one borderless
  row, for `> query` prompts above a list. It keeps the single-line key
  ownership, so Up, Down and Enter still reach the app while it has focus
  (unless its suggestion popup is open); a one-row `textarea` used for the
  same purpose owns them.
- Time-based animation and timeouts driven by the frame clock, which last the
  same at any tick rate (#508): `Context::time`, `Tween::over`,
  `Keyframes::over`, `Sequence::then_over`, `Stagger::over` and `delay_for`,
  `value_at` / `reset_at` / `is_all_done_at`, `Spring::tick_at`,
  `Context::notify_for` and `Context::key_chord_within`. The tick-based forms
  are unchanged and count rendered frames.
- `MultiSelectState::max_visible(rows)` shows a scrolling window of the
  options (#511).
- `FilePickerState::background_scan(true)` reads directories on a worker
  thread, so a slow or very large directory no longer blocks frames (#512).
- `ThemeWatcher::last_error()` reports a reload that was skipped (#513).
- `Event::key_code_release(KeyCode)` and `EventBuilder::key_code_release`
  build a key release for any key, including Enter and the arrows (#515).

### Fixed

- The open `select` dropdown and the `command_palette` scroll to keep the
  highlighted row visible; the palette also takes the mouse wheel and clicks
  on its rows (#511).
- A `SIGTSTP` sent from outside (`kill -TSTP`) suspends on the run-loop thread
  between frames, so no frame is drawn over the shell after the terminal is
  restored (#513).
- The Kitty keyboard protocol is pushed according to whether the capability
  probe actually answered, not whether it was allowed to run (#513).
- `ThemeWatcher::poll` no longer prints to stderr, which wrote over a
  full-screen UI (#513).

### Perf

- An unchanged frame writes nothing; it used to write a 16-byte
  synchronized-output pair (#513).
- `text_input` no longer walks a long value from the start every frame, and no
  longer recounts it against `max_length` on each keystroke (#514).

### Docs

- How to release keyed and per-screen hook state in long-running apps
  (`retain_state_keyed`, `remove_state_keyed`, `retain_screen_state`), with
  soak tests for keys that never repeat (#510).
- The 0.25 to 0.26 migration notes say that a `textarea`, even one row high,
  owns Enter, Up and Down.

### Tests

- One shared counting allocator in `tests/support/`; 13 small test binaries
  merged into two (81 to 70 link steps); coverage for `key_code_release`,
  `is_group_focused`, `bar_chart_grouped_with` and every `*_colored` variant;
  the theme-watcher test can no longer pass when a file event arrives late
  (#515).
- The idle async-message latency test uses a 1 s tick, so a message that waited
  for the next tick (about 500 ms) and prompt delivery (a few milliseconds) are
  far apart even on a loaded runner.

## [0.27.0] - 2026-12-19

### Highlights

- **Streaming markdown no longer hangs on an unfinished string.** A fenced
  code block that is still streaming in (`ui.text("` with the closing quote
  not yet received) sent the keyword highlighter into a loop that grew
  memory until the process was killed. This is the normal state of an LLM
  response mid-stream.
- **Text editing, markdown and large lists cost what changed, not what
  exists.** A keystroke in a 1 MB `textarea` allocates 18 times instead of
  20,018; an unchanged `markdown` or `streaming_markdown` frame parses
  nothing; an open 5,000-item `select` allocates 14 times instead of 5,007.
- **Long-running apps keep a flat heap.** Toasts, static-log lines,
  `StaticOutput` history, markdown documents, highlighted code and prepared
  images are bounded, and `tests/steady_state_memory.rs` fails the build if
  any of thirteen long-running scenarios keeps growing after warm-up.
- **Terminal queries are reliable before and after `run`.** Late probe
  replies are no longer typed into the focused field, queries made before
  `run` read their reply in raw mode, and Kitty's DA1 reply is recognized.

### Breaking

- 23 public enums and structs are now `#[non_exhaustive]`: `Capabilities`,
  `BlitterSupport`, `Blitter`, `MouseMode`, `AsyncRunError`, `DebugLayer`,
  `ToastLevel`, `SpinnerPreset`, `PointerShape`, `GridColumn`,
  `TableColumn`, `PaginatorStyle`, `FilePickerScanStatus`,
  `FilePickerScanError`, `PickerMode`, `ValidateTrigger`, `HunkAction`,
  `HunkDecision`, `DiffLayout`, `DiffLineKind`, `CanvasError`, `TaskOutcome`
  and `Anchor`. A `match` on one of them outside the crate needs a `_` arm,
  and the structs can no longer be built with a struct literal outside the
  crate. Most other public enums (`Border`, `Align`, `ColorDepth`,
  `LoopMode`, ...) already were.
- `KeyEvent::is_char` ignores Shift, so `is_char('G')` matches the `G` a
  terminal reports with `SHIFT` set. Code that used `is_char` to tell a
  shifted key from an unshifted one has to compare `modifiers` itself.
- `grid` and `grid_columns` lay out differently: a short last row keeps the
  column widths of the rows above, a grid with fewer children than columns
  uses `width / cols` cells instead of stretching them, and a focusable
  widget placed directly in a grid takes one cell instead of two.
- A table's multi-selection and range anchor follow their data rows through
  sorting, filtering and row edits instead of keeping their view positions.
- The calendar's selected date stays on its own month while the view pages.
  `selected_date()` used to report the same day number in whichever month
  was shown.
- `ToastState` holds at most `ToastState::MAX_MESSAGES` (64) messages and
  drops expired ones whenever a toast is pushed, not only when `ui.toast`
  renders.
- `Buffer::set_char` / `set_string` drop a zero-width suffix (a variation
  selector) that would change the display width of the grapheme before it.

See `docs/reference/migration.md` ("v0.26.x → v0.27.0").

### Added

- `StaticOutput::with_history_limit`, `set_history_limit` and
  `history_limit` bound how many lines `lines()` keeps. Without a limit a
  long-running `run_static` app kept every line it ever printed.
- `AppState::take_static_log` lets a custom loop around `slt::frame` take the
  lines queued by `ui.static_log(..)`. Lines nobody takes are now kept up to
  a backlog of 10,000 instead of without bound.
- `CalendarState::set_selected_date` selects a date in any month, and
  `CalendarState::set_time` sets the time that `with_time()` displays (it was
  fixed at 00:00).
- `Context::clear_markdown_cache`, `Context::clear_image_caches` and
  `syntax::clear_highlight_cache` give the process-wide caches back at once,
  for example when a transcript or gallery view closes.
- `Debug` for `Tween`, `Keyframes`, `Sequence`, `Stagger`, `Spring`,
  `SchedulerState`, `GutterOpts` and `Buffer`; `Debug`, `Clone` and
  `PartialEq` for `HalfBlockImage`; `PartialOrd`, `Ord` and `Hash` for
  `CalDate`.
- `tests/steady_state_memory.rs` renders thirteen long-running scenarios and
  fails when the live heap keeps growing after warm-up.

### Changed

- Unmodified `KeyMap` character bindings ignore Shift, like
  `KeyEvent::is_char`.
- `confirm()` only reacts to a click on the row it drew in the previous
  frame. A click anywhere at column 0 on the frame it first appeared could
  answer it.
- RGB to 256-color conversion picks the nearest palette entry, including the
  grey ramp. Dark and near-grey colors no longer collapse to the same index.
- `Color::from_str` returns `Unknown` for an undefined bare name of three or
  six letters instead of `InvalidHexDigit`.
- `detect_color_scheme()`, `read_clipboard()` and `capabilities()` put the
  terminal in raw mode for the duration of the query when called before a
  run loop, and `capabilities()` no longer caches a probe it could not send.
- Chart tick labels of 1e15 and above use scientific notation.
- Image widgets read the `SLT_FORCE_*` / `SLT_DISABLE_*` overrides and the
  host environment when a terminal session starts, not on every call. A
  change made in the middle of a session applies from the next session on.
- `markdown` documents, highlighted code and prepared images are evicted
  once they have not been shown for 600 frames, and never while the current
  frame still uses them.
- `ThemeWatcher::poll` ignores an empty file, which is what a save in
  progress looks like, instead of reloading the default theme for a frame.
- `qrcode` 0.15, refreshed lockfile, and `deny.toml` checks the all-features
  dependency graph.

### Fixed

- Late terminal probe replies (`CSI ? … $ y`, `CSI > … c`, the Kitty
  graphics acknowledgement, XTGETTCAP and OSC 11 / OSC 52 replies) are
  dropped by the input parser instead of being typed into the focused field.
- Kitty's `CSI ? 62 ; c` device-attributes reply is recognized, so startup
  no longer waits for the probe timeout there.
- `run_inline` no longer fails with `WouldBlock` when Esc is pressed while
  the startup probes run.
- The default `SIGTSTP` action is restored when no run loop is active; after
  the first run loop ended, `kill -TSTP` no longer stopped the process.
- A panic restores the terminal once. The exit sequence was written by the
  panic hook and again by the session guard.
- A previous panic hook that starts or ends an SLT session no longer
  deadlocks.
- A session that starts while a query on another thread has borrowed raw
  mode keeps raw mode when that query ends.
- The native run loop no longer spins a core when the terminal has zero
  columns or rows, and keeps reading input while it waits out the frame-rate
  cap instead of sleeping through it.
- A selection drag held past the end of a scrollable stops rendering once
  nothing can scroll further.
- `run_async` checks for a pending wake without entering the Tokio runtime
  from the render thread. That check used to register a timer on the
  application's runtime every 4 ms, which woke the runtime's thread about 450
  times a second; it now wakes only for its own work. It also panicked the
  render thread on a runtime built without `enable_time` or shutting down.
- Accessible mode no longer prints "No options available." in a loop for an
  empty select.
- The keyword fallback highlighter no longer loops, growing memory without
  bound, on a line with an unclosed string (see Highlights).
- Table sorting uses a total order, so a column mixing numbers and text
  cannot panic the sort; a stale `page` is clamped before rendering.
- Calendar header arrows are clickable where they are drawn, and an
  out-of-range `month` no longer panics month navigation.
- Tab clicks land on the clicked tab and tooltips fit their text under every
  density preset.
- Inverted min/max constraints lay out (the maximum wins) instead of
  panicking in `u32::clamp`; `Padding` and `Margin` totals saturate.
- Wrapped text no longer draws past its own height.
- A y-axis title with wide or combining graphemes, and degenerate manual y
  ticks, keep the chart axis straight.
- Focusable widgets placed directly in a grid take one cell each (they took
  two and lost their focus slot), and a modal or popover inside a grid stays
  floating.
- `screen()` tracks navigation by `ScreenState::id()` rather than by the
  address of the state, which could alias another state.
- Out-of-range public fields no longer panic `scrollbar`, gutter highlights,
  `scroll_to_current_highlight` or the color picker; a command palette or
  hex input cursor past the end no longer swallows Backspace.
- `ui.link(..).truncate()` truncates. The option was ignored for links.
- Several `key_chord` calls in one frame keep their own progress, and a
  pending prefix expires even when its call site is not rendered.
- An accepted text-input suggestion goes through the same normalization as
  typed text; Esc is only consumed while the suggestion popup is open; the
  color picker's hex field ignores Ctrl/Alt chords.
- `TestBackend::line` returns an empty line for a row outside the buffer,
  and the link opener's child process is reaped.
- `PtyBackend` no longer queries the real terminal on every frame.

### Perf

- An unchanged `markdown` frame replays the parsed document instead of
  parsing it again, and a growing document is parsed from its last finished
  block. `streaming_markdown` parses only the appended tail, and a fenced
  code block shares its cached highlight instead of deep-copying it. Output
  is cell-for-cell identical to 0.26.2 across the repository's own docs
  rendered at three widths through every rich-text entry point.
- Image widgets no longer hash and compare the whole image on every frame,
  and a frame that shows more images than the cache holds no longer evicts
  its own images (17 thumbnails were re-encoded every frame).
- The highlight cache counts the highlighted output it keeps, not only the
  source, against its 16 MiB budget.
- Flushing combining-mark, Thai, ZWJ-emoji and flag clusters allocates
  nothing (one allocation per changed cell before), truncated text allocates
  no more than plain text, and relinking the same cells each frame reuses
  the link storage.
- Text editing no longer copies or re-wraps the document per frame. On a
  1 MB, 20,000-line document a `textarea` keystroke went from 20,018
  allocations (1.5 MB) to 18, a wrapped `code_editor` idle frame from 20 ms
  to 56 µs, and an unfocused 64 KB `text_input` frame from 3.95 ms to 6 µs.
- An open `select` with 5,000 items allocates 14 times per frame instead of
  5,007, and a 5,000-entry command palette 17 instead of 5,004. Gutter
  highlights use a binary search over sorted ranges.
- `tree` and `directory_tree` walk the nodes in place: a 10,000-row frame
  allocates a quarter of what it did.
- `TableState::insert_row` and `remove_row` index and measure the edited row
  only, and filtering or reordering no longer re-measures column widths.
- `capabilities()` no longer calls `isatty` on every frame.

### Docs

- Thirty rustdoc examples that were marked `ignore` are compiled and run.
  One of them called a method that does not exist.
- `docs/reference/migration.md` gains a "v0.26.x → v0.27.0" section.
- CI builds the documentation with warnings denied (stable, plus an advisory
  docs.rs-configured nightly leg), runs weekly and on demand, and tests
  `slt-wasm`, the comparison benchmark and the release smoke scripts.
  Dependabot opens grouped monthly update PRs.

## [0.26.2] - 2026-12-09

### Fixed

- Handle VTE's bare XTGETTCAP failure reply as a terminal response. Apps
  with an Escape quit binding stay open at startup in Ptyxis and GNOME
  Terminal (#502, closes #501).
- Preserve recognized probe replies across read boundaries and test that
  regular keyboard input still reaches the application.
- Restore Rust 1.100 Clippy checks in the games demo and canvas tour.
- Refresh dependency floors and lockfiles for current RustSec advisories.
- Verify the native crate in the release smoke test (#498).

## [0.26.0] - 2026-10-18

### Highlights

- **Faster than ratatui on every matched workload** (#482-#491, #493-#495).
  The frame kernel, buffer, flush and text paths were rebuilt: v0.25.0 was
  1.7-3.5x *slower* than ratatui on the same workloads; 0.26.0 is 2.2x to
  27x faster, and `ui.list` / `ui.table` make no allocation of their own on
  a steady frame. `bench/ratatui-compare`, both arms through their real
  per-frame path into a `Vec<u8>`, median µs per frame (median of three
  runs):

  | Workload | SLT 0.25.0 | SLT 0.26.0 | ratatui 0.30.2 | 0.26.0 vs ratatui |
  |---|---|---|---|---|
  | Dashboard, 200x60 | 213.6 | **10.2** | 106.9 | 10.5x faster |
  | 10k-item `ui.list`, 100x50 | 1,834.0 | **23.0** | 622.1 | 27x faster |
  | Table 1000x6, 200x60 | 1,037.9 | **55.8** | 997.5 | 17.9x faster |
  | 60 nested bordered boxes, 240x80 | 1,104.8 | **157.8** | 340.0 | 2.2x faster |
  | One cell changes per frame, 200x60 | 218.1 | **10.2** | 107.0 | 10.5x faster |
  | Idle (nothing changes), 200x60 | 213.2 | **10.3** | 106.8 | 10.4x faster |

  Steady allocations per frame (SLT 0.26.0 / ratatui): dashboard 21 / 79,
  list 0 / 20,056, table 0 / 25,104, nested boxes 60 / 273. Apple M3 Pro,
  macOS, rustc 1.98.0, 2026-10-18, on a shared host (load average ~4-5);
  the 0.25.0 column was recorded earlier on the same host and toolchain.
  Absolute numbers carry noise; the ratios held across runs. Method and
  caveats: docs/internals/performance.md#vs-ratatui-matched-harness.
- **Web-grade pointer model, mouse on by default** (#438-#444, #452): plain
  `slt::run` captures clicks, wheel and drags (`MouseMode::Drag`, `Click`
  over SSH/mosh, hover opt-in); one press activates one target; presses
  carry press / release / drag capture; nested scrollables chain the wheel;
  scrollables anchor content and can stick to the bottom; tooltips wait for
  a dwell delay.
- **Focus and shortcut correctness** (#453, #454, #462, #464): focus follows
  the widget instead of the slot number, keys a focused text field edits
  with never reach `ui.key(..)` shortcuts in either call order, the new
  `ui.shortcut(..)` matches modifiers exactly, and `modal()` traps focus by
  default.
- **Text selection, clipboard and undo in text fields** (#465, #415):
  keyboard and mouse selection in `text_input` / `textarea` that never
  splits a grapheme, Ctrl+C / Ctrl+X over OSC 52, undo / redo in
  `text_input`, and a byte-bounded delta undo history.
- **Menus, popovers, disabled scopes and state styles** (#458, #459):
  `popover`, `context_menu`, `menu_bar`, `ui.disabled(cond, ..)`, and the CSS
  pseudo-classes as builder calls (`hover_bg`, `focus_bg`,
  `focus_within_bg`, `active_bg`, ...).
- **New widgets and modes**: `ui.code_editor` (#466), `ui.diff` (#467), an
  opt-in `ratatui` feature that renders ratatui widgets inside SLT
  containers (#470), and an accessible linear output mode for screen
  readers and pipelines (`SLT_ACCESSIBLE=1`, #469).
- **One meaning per name** (#456, #457, #460, #463): option builders
  (`ui.button(..).variant(..).colors(..)`), a scoped `Text` builder,
  `slt::prelude`, and removal of everything deprecated in 0.20-0.22.
- **Docs as a learning path** (#480, #492): a numbered guide (01-11),
  `coming-from/` pages for web and ratatui developers, reference and
  internals sections, and every user-facing Rust snippet compiled with
  warnings denied.

### Breaking

- Upgrade notes for every item below, with before / after code:
  [docs/reference/migration.md](docs/reference/migration.md#v025x--v0260)
  ("v0.25.x → v0.26.0").
- The mouse is on by default (#444, owner decision).
  `RunConfig::default()` resolves to `MouseMode::Drag` locally (clicks,
  wheel, drag handles, scrollbar thumbs and the built-in text selection) and
  to `MouseMode::Click` when an SSH or mosh session is detected, so plain
  `slt::run` apps react to the mouse out of the box without a motion flood.
  Inline and static runs (`run_inline*`, `run_static*`) default to
  `MouseMode::Off` so CLI-style apps keep the terminal's scrollback wheel and
  native selection (`RunConfig::effective_inline_mouse_mode()`).
  Hover styling and tooltips need `MouseMode::Hover`. The `RunConfig::mouse`
  field is replaced by `mouse_mode: Option<MouseMode>` (`None` = automatic);
  `RunConfig::mouse(true)` is kept and maps to `Hover` (the previous
  any-motion behavior), `mouse(false)` to `Off`. While the mouse is captured
  the terminal's native selection is replaced by SLT's; most emulators still
  select natively with Shift-drag, or use `MouseMode::Off`.
- Each mouse press now activates only the topmost, innermost
  interactive slot under the pointer (#439). A button in a non-modal
  `overlay` no longer also clicks the container behind it, and a clickable row
  inside a clickable card sets `clicked` on the row only. `right_clicked` and
  `double_clicked` follow the same rule; `hovered` keeps its containment
  meaning. Overlay roots, `overlay_at`/`modal_at` positioning wrappers and
  tooltips are transparent to hit-testing, so only overlay content blocks the
  widgets underneath. Migration: read `Response::clicked_any` for the old
  containment check, or call `.bubble_clicks()` on the outer container.
- `Context::text`, `styled`, `link` and `timer_display` return a
  scoped `slt::Text<'_>` builder instead of `&mut Context` (#457). Its style,
  size and margin options (`bold`, `fg`, `gradient`, `w`, `m`, `wrap`,
  `truncate`, `align`, `with_if`, ...) edit that one element in place, so
  `ui.text("x").bold().fg(c);` keeps working while
  `ui.text("x").bold().button("Save")` no longer compiles. `Text::show()`
  returns the element's `Response`. The builder adds no allocation per call.
  `scripts/api_audit.sh` V1 now only counts non-deprecated `impl Context`
  methods, shrinking its allowlist from 31 to 7 entries.
- `button`, `badge`, `stat`, `help`, `separator`, `progress`,
  `progress_bar`, `slider`, `line_chart` and `area_chart` return builders
  instead of `Response` (#460). Field access, `.on_click(ui, ..)` /
  `.on_hover(ui, ..)` chains and statements compile unchanged; storing the
  result as a `Response` value needs `.show()`. Rendering without options is
  unchanged (cell-for-cell, checked against 0.25 in the plain, focused and
  hovered states).
- `Response` is no longer `#[must_use]` as a type (#456): `ui.col(..)`,
  `ui.row(..)`, `ui.separator()`, `ui.badge(..)`, `ui.alert(..)` and the other
  layout/display calls are plain statements without `let _ =`, and
  `Response::{on_hover, on_hover_ui, on_click, ..}` can end a chain. Only
  the button keeps `#[must_use]` (on the `Button` builder type since #460),
  because its `clicked` flag is its only output.
- `Context::modal(f)` is now exactly `modal_with(ModalOpts::default(), f)` and
  traps focus by default, as `ModalOptions` already documented (#462).
  `modal_with(ModalOpts::new().tab_trap(false), f)` restores the old
  behavior. `modal_at` / `modal_at_offset` became thin wrappers over
  `modal_with` and trap too.
- Tests: `TestBackend::run_with_events` keeps the focus state
  carried from the previous frame instead of resetting it to slot 0 before
  every call (#464), so "press Tab, then type" reaches the second input.
  `render_with_events(events, 0, 0, f)` still forces slot 0. Every in-repo
  `run_with_events` test passed unchanged under the new behaviour.
- Behaviour: `list`, `list_colored`, `list_reorderable*` and unpaged
  `table` / `table_colored` / `table_with` now scroll themselves (#487). They
  are at most as tall as the content height their parent leaves below them
  (the terminal height at the top level), build only the rows that fit, and
  keep the selected row in view; table headers and the rule stay pinned.
  Lists and tables that fit render exactly as before. An app that wrapped a
  long `ui.list` in its own `scrollable` now gets a list sized to that
  viewport that scrolls itself, instead of all rows for the outer scroller.
  Siblings below a long list need a sized parent (`.grow(1)`, `.h(n)`,
  `.max_h(n)`) to stay visible, as before. Paged tables, `virtual_list` and
  `virtual_list_variable` are unchanged.
- Public dependencies upgraded to `crossterm` 0.29 and
  `compact_str` 0.10 (#475). The `slt::crossterm` re-export and
  `event::from_crossterm` now use crossterm 0.29 types, and `Cell::symbol` is a
  `compact_str` 0.10 `CompactString`. Default native builds now compile a single
  `rustix` (1.x) instead of 0.38 + 1.x. crossterm is built with its 0.28 default
  feature set (`bracketed-paste`, `events`, `windows`); 0.29's `derive-more`
  feature is not enabled by SLT. Event decoding behaviour is unchanged.
  Migration: apps that pass events to `from_crossterm` or name crossterm types
  must use crossterm 0.29 (or `slt::crossterm`) to avoid two crossterm
  versions; code that names `CompactString` for `Cell::symbol` must use
  `compact_str` 0.10. MSRV stays at 1.88; `tree-sitter-highlight` stays on 0.26
  because 0.27 requires Rust 1.90, and the MSRV CI job now checks
  `--all-features` (every `syntax-*` grammar) on 1.88.
- Behaviour: while a text-entry widget (`text_input`,
  `textarea`, `form_field`, an open `command_palette`) owns focus, `key`,
  `key_code`, `key_mod`, `consume_key` and `consume_key_code` no longer report
  the keys it edits with: printable keys without Ctrl / Super / Meta,
  Backspace, Delete, Left, Right, Home, End, and for multi-line editors Enter,
  Up and Down (#453). The result no longer depends on whether the check runs
  before or after the widget, so the Quick Start `if ui.key('q') { ui.quit() }`
  is safe next to a form. Ownership follows the slot focused as the frame
  starts (a click that moves focus releases the keys in the same batch); on an
  app's first frame nothing is withheld. Ctrl/Super/Meta chords (#349), Esc,
  Tab and F-keys are unchanged. Migration: code that intentionally reads typed
  characters while a field is focused switches to `raw_key`.
- Behaviour: a focused `text_input` now handles Ctrl+A, Ctrl+Z,
  Ctrl+Y and, while text is selected, Ctrl+C / Ctrl+X itself (#465); a
  focused `textarea` additionally owns Ctrl+K as before. Those chords are
  withheld from `key_mod` / `shortcut` while the widget owns focus, in either
  call order. Ctrl+C without a selection still reaches the app. Copying with
  Ctrl+C needs `RunConfig::handle_ctrl_c(false)`, because the default config
  quits on Ctrl+C before the frame runs.
- `Context::line` returns `Response`, like `ContainerBuilder::line`, instead
  of `&mut Self` (#463).
- `use_state_named` and `use_state_keyed` share one slot map (#463): the same
  id from either call is one slot, and `remove_state_keyed` /
  `retain_state_keyed` / `keyed_state_count` include named ids. Before, the
  two were independent maps.
- Items deprecated in 0.20 - 0.22 are removed (#463); the full list and each
  replacement are under Removed.
- `Response` gained public fields (`disabled`, `clicked_any`, `hovered_top`,
  `pressed`, `released`, `drag_started`, `dragging`, `drag_delta`,
  `middle_clicked`, `modifiers`; #439, #442, #458): code that builds a
  `Response { .. }` literal must add `..Response::default()`.
- `ModalOptions` is renamed `ModalOpts` and is `#[non_exhaustive]` (#462):
  `ModalOptions { tab_trap: true }` literals no longer compile; write
  `ModalOpts::new().tab_trap(true)`. The old name stays as a deprecated alias.
- Behaviour changes listed under Changed that existing apps and snapshot
  tests can observe: tooltip dwell delay (#452), scroll anchoring on by
  default (#443), wheel chaining between nested scrollables (#440, under
  Fixed), focus that follows the widget (#454), `group_hover_*` per instance
  and not on focus (#458), the select dropdown as an overlay (#459), richer
  color-depth detection with `TERM=dumb` as `NoColor` (#447), the Kitty
  keyboard probe (#448), the OSC 52 payload cap (#446), the window title
  restore (#468) and the byte-bounded undo history (#415).

### Added

- Idle frame skipping, opt-in (#490): `RunConfig::idle_redraw(false)` makes
  `run_with`, `run_inline_with`, `run_static_with` and `run_async_with` skip
  the frame pipeline on ticks where nothing can change (no input, resize,
  async message or task completion, resume, due frame request, or pending
  follow-up frame). An idle app then writes no bytes and builds no frames.
  New `Context::request_frame()` / `request_frame_after(Duration)` let a
  closure that shows time-dependent state ask for the next frame; built-in
  animations (`Tween`, `Spring`, `Keyframes`, `Sequence`, `Stagger`,
  `animate_bool` / `animate_value` and their `_keyed` forms), spinners,
  toasts, notifications,
  streaming cursors, scheduler timers, `elapsed`, tooltip delay, hover
  timeout, chord timeout and selection auto-scroll request their own frames.
  The default stays `idle_redraw(true)` (every tick renders) because SLT cannot
  see clock or cross-thread reads inside the closure. `Context::tick()` counts
  rendered frames, so it does not advance while an opted-in loop is idle.
  Measurements are in docs/internals/performance.md#idle-cost.
- Widget builders with one configuration mechanism each (#460):
  `ui.button(label)` returns `Button` with `.variant(..)` and `.colors(..)`,
  which compose (`ui.button("Delete").variant(ButtonVariant::Danger)
  .colors(&c)` was impossible before); `badge`, `stat`, `separator`,
  `progress` / `progress_bar` return `Badge` / `Stat` / `Separator` /
  `ProgressBar` with `.color(..)`, `help` returns `Help` with `.key_color(..)`
  / `.text_color(..)`, `slider` returns `Slider` with `.step(..)`, and
  `line_chart` / `area_chart` return `LineChart` with `.color(..)`. Every
  builder dereferences to its `Response` and has `.show()`. `grid_columns`
  is the new name of `grid_with`. Each builder records its widget where it
  is written: immediately (`Button`, the display builders, like `Text`) or,
  when an option changes input handling or rasterization (`Slider`,
  `LineChart`), when the response is first read or at the end of the
  statement, before anything else can be recorded. No extra allocation per
  call.
- `slt::prelude` (#463): `use slt::prelude::*;` imports the run entry points,
  `Context`, the builders, the style vocabulary, `KeyCode` / `KeyModifiers`,
  `MouseMode` and the common widget states, but not the `crossterm`
  re-export, so a glob import no longer shadows the application's own
  `crossterm` dependency.
- `StateHandle<T>`, an alias of `State<T>` that names the hook handle apart
  from widget state structs (#463).
- `ContainerBuilder::fg` (same as `text_color`) and
  `ContainerBuilder::w_ratio` / `h_ratio` (same as `Constraints`) (#463).
- `scripts/api_audit.sh` checks V8 (`_with` needs a closure parameter), V9
  (`_colored` takes `&WidgetColors` and the set is frozen) and V10 (the 0.26
  removed / renamed names stay gone, `Context::line` returns `Response`), all
  gated in `--strict`; `scripts/check_doc_examples.py` compiles maintained
  recipes with `#![deny(deprecated)]` (#460, #463).
- Element-level interactive state styles on `ContainerBuilder` (#458), the
  CSS pseudo-classes as builder calls: `hover_bg` / `hover_fg` /
  `hover_border_fg` (`:hover`, from the container's own previous-frame rect,
  so identical code in a loop styles each row on its own), `focus_bg` /
  `focus_fg` / `focus_border_fg` (`:focus`, the focusable registered right
  before the container), `focus_within_bg` / `focus_within_border_fg`
  (`:focus-within`), and `active_bg` / `active_fg` / `active_border_fg`
  (`:active`, left button held after pressing). `ContainerStyle` gains the
  same fields. Containers that set none of them do no extra work.
- `Context::disabled(cond, |ui| ..)` and `Context::is_disabled()` (#458):
  widgets inside keep their focus slot (focus indices after them do not move
  when `cond` toggles) but Tab, Shift+Tab and click-to-focus skip them, they
  ignore clicks, Enter, Space and typing, render with the theme's `text_dim`,
  and report the new `Response::disabled`. Works for every built-in widget and
  for custom widgets on `register_focusable` / `interaction`.
- `Context::animate_bool_keyed` / `animate_value_keyed` take a runtime
  `impl Into<String>` key (stored with `use_state_keyed` state, so
  `remove_state_keyed` / `retain_state_keyed` compact them) for per-row
  transitions (#458).
- Element-anchored overlays and menus (#459): `Context::popover(rect,
  Placement, f)` floats a bordered panel next to an element, flipping to the
  opposite side at a screen edge and clamping inside the terminal
  (`PopoverResponse::{placement, dismissed}`); `Context::context_menu(&mut
  MenuState, &response)` opens at the pointer on right click or below a
  focused trigger on `Shift+F10` / `Menu`; `Context::menu_bar(&mut
  MenuBarState)` opens with a click, `F10` or `Alt+letter`. Menus support
  shortcut hints, separators, disabled items and submenus, skip disabled
  items on the keyboard, close on `Esc` or an outside click that does not
  reach the widget underneath, and return focus to the trigger. New types:
  `Placement`, `MenuItem`, `MenuState`, `MenuBarState`, `PopoverResponse`.
  New example: `menus`.
- `ModalOpts` (#462) at the crate root, `#[non_exhaustive]` with builders
  `ModalOpts::new().tab_trap(bool).anchor(Anchor).offset(dx, dy)`, so
  anchored modals can trap focus.
- `TestBackend::step(events, &mut f)`, `press(code, &mut f)` and
  `type_text(s, &mut f)` (#464): chainable one-frame steps that borrow a
  single `FnMut` render closure and keep focus, so a multi-step interaction
  test runs over plain `&mut` state without `RefCell`.
  `EventBuilder::hover(x, y)` is an alias of `mouse_move` for hover tests.
- Accessible linear output mode for screen readers and pipelines (#469):
  `RunConfig::accessible(bool)`, enabled by default with `SLT_ACCESSIBLE=1`
  (an explicit call wins). `run`, `run_inline` and `run_static` then never
  take over the screen (no alternate screen, cursor movement, colors or mouse)
  and stdin / stdout need not be terminals. Display text is printed once when
  it changes, focus moves are announced (`Focused: Username, text field`), and
  `text_input` (masked input read without echo), `textarea`, `select`,
  `radio`, `multi_select`, `checkbox`, `toggle`, `confirm`, `button` and
  `form_field` become sequential prompts whose answers reach the widget as
  normal `changed` / `submitted` / `clicked` responses; validation errors are
  printed and the field is asked again. New `Context::a11y_label` names the
  next widget and `Context::is_accessible` lets apps drop visual-only hints.
  The visual path pays one `bool` check per widget. `run_async` keeps the
  visual renderer for now. Screen-reader walkthroughs (VoiceOver, Orca) are
  not yet recorded; see docs/guide/11-terminal-compatibility.md#accessibility.
- `Response::clicked_any` (raw "a press landed in my rect"), `Response::hovered_top`
  (the single slot a press at the pointer would hit) and
  `ContainerBuilder::bubble_clicks()` to let an ancestor also receive clicks
  from its descendants (#439).
- Pointer event model (#442): no press is dropped any more. Presses that
  arrive in one input batch are dispatched one per frame, like sequential DOM
  events, so each is hit-tested against the layout the previous press
  produced (two clicks in one batch activate two widgets). `Response` gains
  `pressed`, `released`,
  `drag_started`, `dragging`, `drag_delta`, `middle_clicked` and `modifiers`.
  A press captures the pointer for its target until the release. Capture
  follows the widget's stable key (keyed or named focusable, text widgets,
  `ui.group`) through slots inserted or removed before it; anonymous
  containers are captured by slot position.
  `RunConfig::click_on_release(bool)` (default `false`) makes `clicked` fire
  on a release inside the pressed widget, so dragging off cancels.
  `TestBackend::with_run_config` renders headless frames with a custom
  `RunConfig`.
- `ContainerBuilder::overscroll_contain()` keeps wheel events inside a
  scrollable at its limit, like CSS `overscroll-behavior: contain` (#440).
- Scroll anchoring and stick-to-bottom for every `scrollable` (#443).
  `ScrollState::anchor` (default `true`) keeps the visible content in place
  when content above the viewport changes height; `ScrollState::stick_to_bottom`
  (field, plus the `stick_to_bottom(bool)` builder) follows appended content
  while the view is at the end. Focus reveal wins on the frame focus moves.
- `MouseMode::{Off, Click, Drag, Hover}` and `RunConfig::mouse_mode(..)` /
  `RunConfig::effective_mouse_mode()` choose how much pointer activity the
  terminal reports (#444). Each mode writes only its DEC modes (`?1000h ?1006h`
  for Click, plus `?1002h` for Drag or `?1003h` for Hover) and restores them in
  reverse order on exit, panic and suspend; the urxvt `?1015` encoding is no
  longer requested. `Terminal::new` / `InlineTerminal::new` accept a
  `MouseMode` (a `bool` still works).
- Tooltip dwell delay, hover timeout and pointer shapes (#452):
  `RunConfig::tooltip_delay(Duration)` (default 500 ms),
  `RunConfig::hover_timeout(Option<Duration>)` (default `None`) and
  `ContainerBuilder::pointer_shape(PointerShape)` (OSC 22, opt-in via
  `RunConfig::pointer_shapes(true)`, follows the hovered slot with CSS
  `cursor` inheritance). The pointer shape travels with the terminal
  metadata (#468): written only on change and reset to the default pointer
  on exit, panic and suspend. The text cursor shape is the #468
  `set_cursor_shape(CursorShape)` setter. `EventBuilder::mouse_move` and
  `PtyBackend::with_run_config` support testing them.
- `ContainerBuilder::draggable()` marks a custom drag handle so pressing it
  never starts the built-in text selection (#438).
- `RunConfig::text_selection(bool)` (default `true`) turns SLT's built-in
  text selection and copy-on-release off for apps with their own drag or
  selection model (#438).
- `ListState` and `TableState` selection helpers that are correct under a
  filter or sort (#455): `selected_index()` / `set_selected_index()` (data
  index), `selected_view_index()` / `set_selected_view_index()` (view index)
  and `remove_selected()`, which removes the item or row the user sees
  highlighted. The table setters switch to the row's page when paged.
- `ui.code_editor(&mut CodeEditorState)` (#466): an editable,
  syntax-highlighted code field built on `TextareaState` (same keys,
  selection, clipboard and undo / redo) with a right-aligned line-number
  gutter, current-line tint, bracket-match highlight, horizontal scrolling or
  soft wrap, Tab / Shift+Tab indentation (selection-aware, spaces to the next
  tab stop or hard tabs) and Enter auto-indent. Highlighting uses the
  `syntax-*` features (plain fallback with identical editing) and is cached
  per chunk of top-level items, so a keystroke re-highlights only the edited
  chunk; only visible rows are rendered. New bench `benches/code_editor.rs`
  measures keystroke-to-render on a 2,000-line Rust file (0.31 ms median,
  0.37 ms p99 on Apple Silicon with `syntax-rust`, versus 9.8 ms to
  re-highlight the whole document), and
  `cargo run --example code_editor` demos it. While focused the editor owns
  Tab / Shift+Tab (`CodeEditorState::tab_indents(false)` opts out).
- `TextareaState::history_max_bytes(bytes)` (default 8 MiB) bounds the bytes
  retained by undo records, with `history_bytes()` / `history_bytes_cap()`
  getters (#415). New bench `benches/textarea_history.rs`, alloc diagnostic
  modes `SLT_AUDIT_FILTER=textarea_paste` / `textarea_wrapped_idle`, and the
  ignored measurement `tests/textarea_retained_memory.rs`.
- `Context::register_focusable_keyed(key)` for custom widgets whose focus
  should follow a stable `Hash` key, `Context::focused_key()`, and
  `TextInputState::focus_key()` / `TextareaState::focus_key()` (#454).
- Text-input builders (#461): `TextInputState::clear()` (value, cursor,
  validation errors, suggestion popup), `set_value(..)` (clamped to
  `max_length` graphemes, cursor at the end, line breaks become spaces),
  `masked(bool)` builder and `TextInputState::password()`;
  `FormField::masked(bool)` / `password()` / `key(..)`; keyed form access via
  `FormState::get(key)` and `FormState::field_mut(key)` (explicit key first,
  then the label of unkeyed fields), which survives field reordering.
- Text selection in `text_input` and `textarea` (#465): Shift + arrows /
  Home / End, Shift+Ctrl/Alt + Left/Right by word (also new plain
  Ctrl/Alt + Left/Right word movement in `text_input`), Shift+Up/Down in
  `textarea`, Ctrl+A select all (`ctrl_a_select_all(false)` opts out), and
  with mouse capture press-drag, double-click word and triple-click
  everything (`text_input`) or the line (`textarea`). Typing, Enter or paste
  replaces the selection as one undo step; Backspace/Delete remove it; Ctrl+C
  copies and Ctrl+X cuts through OSC 52 (`copy_to_clipboard`). Masked inputs
  never copy plaintext (copy is a no-op, cut only deletes) and a
  double-click there selects everything rather than revealing word
  boundaries. Ranges are grapheme indices, so CJK, ZWJ emoji, flags and
  combining marks are never split; wide graphemes highlight both cells and
  soft-wrapped textarea lines highlight per visual line. API:
  `selection()`, `selected_text()`, `select_all()`, `set_selection(..)`,
  `clear_selection()` on both states (`(row, col)` pairs for textarea).
  `TextInputState` gains undo/redo (Ctrl+Z, Ctrl+Y / Ctrl+Shift+Z, 100 steps,
  typing bursts coalesce). New theme token `Theme::selection_bg`
  (`ThemeBuilder::selection_bg`, default `None` = `selected_bg` /
  `selected_fg`) and `Theme::text_selection_style()`. A drag inside a text
  widget no longer starts the screen-level selection overlay.
- `Context::set_title`, `set_progress`, `set_status`, and `set_cursor_shape`
  with `Progress` (OSC 9;4), `ProgramState` / `ProgramStatus` (OSC 7501), and
  `CursorShape` (DECSCUSR). Setters persist until changed, emit only on
  change, are capability-gated (progress only on known hosts, status only on
  direct terminals, nothing for `TERM=dumb`), and are undone on exit, suspend,
  and panic cleanup. `terminal_title`, `terminal_progress`, `program_status`,
  and `cursor_shape` expose the recorded state, including on `TestBackend`.
  New `SLT_FORCE_PROGRESS` / `SLT_DISABLE_PROGRESS` and
  `SLT_FORCE_PROGRAM_STATUS` / `SLT_DISABLE_PROGRAM_STATUS` flags (#468).
- `Context::clipboard_status` and `ClipboardStatus` (`Sent`, `TooLarge`,
  `WriteFailed`) report the previous frame's OSC 52 outcome.
  `RunConfig::clipboard_passthrough(true)` wraps OSC 52 for tmux
  (`ESC P tmux;` with doubled `ESC`) and GNU screen (DCS chunks);
  `RunConfig::clipboard_max_bytes` caps the payload (#446).
- `ColorDepth::resolve(&Capabilities)` applies the environment chain plus the
  startup probe (#447).
- `Capabilities::kitty_keyboard` is populated from the `CSI ? u` probe (#448).
- `RunConfig::ambiguous_wide(true)` measures East Asian Ambiguous characters as
  two columns in the buffer, layout, wrapping, and truncation;
  `RunConfig::width_conservative` and the opt-in startup `RunConfig::width_probe`
  (CPR measurement of VS16, ZWJ, skin-tone, and flag clusters on fullscreen
  direct terminals) resolve the cluster-width policy. The flush-side cursor
  reposition that consumes it lands with #441 (#449).
- Opt-in `ratatui` feature (#470): `ContainerBuilder::ratatui(|area, buf| …)`
  and `ratatui_widget(widget)` render ratatui-core `Widget`s inside SLT
  containers, honouring scroll/clip geometry, wide graphemes and the parent
  background; `From` conversions map `Color`, `Modifiers` and `Style` both
  ways (lossy cases documented in `slt::ratatui_compat`). Depends only on
  `ratatui-core` 0.1 (ratatui 0.30, no backend) and is not part of `full`, so
  default and `full` dependency trees are unchanged.
- Diff viewer widget (#467): `DiffState::from_unified(patch)` parses
  multi-file unified / `git diff` output (renames, copies, created/deleted
  files, binary markers reported but not rendered, `\ No newline at end of
  file`) with no new dependency, returning `DiffParseError` for malformed
  input instead of panicking; `DiffState::to_unified()` writes it back.
  `ui.diff(&mut state)` renders it unified or side by side
  (`.layout(DiffLayout::Split)`, unified below `.split_min_width`) with an
  old/new line-number gutter, collapsible hunks (Enter/Space or a click on the
  header), keyboard navigation (`j`/`k`, `]`/`[`, `n`/`p`, configurable via
  `DiffKeys`) and per-hunk accept/reject reported once in
  `DiffResponse::hunk_actions`. Rendering is virtualized (one command per
  visible row), long lines truncate at grapheme boundaries with tab expansion,
  and syntax highlighting reuses the `syntax-*` features per file extension.
  Added/removed backgrounds derive from the theme's `success` / `error`
  colors; override them with `DiffColors`. New example: `diff_viewer`.
- `Context::shortcut(code, modifiers)`: order-independent shortcut query with
  exact modifier matching (Shift ignored for characters) that follows the
  text-focus key rule (#453, see Breaking), and `Context::raw_key(c)`, which ignores both the
  modal guard and text-focus ownership (#453). `raw_key_code` / `raw_key_mod`
  now also document that they ignore text-focus ownership.

### Changed

- `TextareaState` and `TextInputState` undo history stores each step as an
  edit record (the changed rows, or bytes for a text input, before and
  after) against one shared copy of the document instead of a full copy per
  step, and evicts the oldest steps when records exceed the byte budget
  (#415). Undo/redo results, typing-burst coalescing, selection replacement
  as one step, code-editor indent/dedent steps and rejected-paste behavior
  are unchanged; direct writes to `lines` / `value` between edits are still
  captured exactly.
- `Response` is `Copy` (#460), so `Response` methods chain off a builder.
- Variant buttons (`.variant(..)`, formerly `button_with`) honour the
  `RunConfig::widget_theme` button colors like the plain button does; with
  the default widget theme they render as before (#460).
- An open `select` dropdown floats in an overlay below the trigger (above it
  near the bottom edge) instead of pushing the widgets after it down, and a
  click outside closes it without reaching the widget underneath (#459).
- `group_hover_bg` / `group_hover_border_style` (and `is_group_hovered`
  inside a group) follow the hovered group *instance*: rows that share a
  group name no longer all highlight together. They also no longer fire when
  a child of the group has keyboard focus; use `focus_within_bg` /
  `focus_within_border_fg` for that (#458). The text-level
  `Context::group_hover_fg` / `group_hover_bg` follow the hovered instance
  too but still also react to focus.
- Hover tooltips wait for `RunConfig::tooltip_delay` (500 ms by default) while
  the pointer rests on the same target, instead of appearing on the first
  hovered frame (#452). `tooltip_delay(Duration::ZERO)` restores the old
  behavior. Tooltip panels are transparent to clicks (#439).
- Scrollables anchor by default (#443): collapsing or growing content above
  the viewport now adjusts `ScrollState::offset` by the height change instead
  of letting the visible text jump. Set `ScrollState::anchor = false` for the
  previous raw-offset behavior.
- Focus follows the widget, not the slot number (#454). `text_input`,
  `textarea` and `form_field` key their focus slot by a process-unique id
  stored in their state (a `Clone` gets a fresh id), and
  `register_focusable_named` keys its slot by the name. When focusables are
  inserted or removed before the focused widget, focus (and
  `gained_focus` / `lost_focus`) stays on that widget; clicks and
  `focus_by_name` resolve to the identity of their target. If the focused
  widget itself disappears, focus moves to the nearest surviving slot
  (clamped instead of wrapped) on the next frame. Explicit moves (Tab,
  `set_focus_index`, `focus_next`, group navigation, screen and modal focus
  traps) keep their positional semantics. A keyed widget whose key was not
  registered on the previous frame (for example state rebuilt inside the
  closure each frame) keeps the 0.25 positional behaviour.
- Color depth auto-detection resolves a precedence chain (#447): `NO_COLOR` /
  `TERM=dumb` (now `NoColor`), then `COLORTERM` or a probe-confirmed XTGETTCAP
  `Tc`, then terminal identity (`TERM` `xterm-kitty` / `xterm-ghostty` /
  `wezterm`, `TERM_PROGRAM` `iTerm.app` / `WezTerm` / `ghostty` / `vscode`),
  then a VT-enabled Windows console, then `256color`. Many terminals now get
  more colors; explicit `RunConfig::color_depth` still wins over everything.
- `RunConfig::kitty_keyboard(true)` pushes the protocol only when the terminal
  answers `CSI ? u` (sent with the DA1 sentinel, no extra timeout), or when
  `SLT_FORCE_KITTY_KEYBOARD` is set; hosts where queries are skipped keep the
  policy-only behavior (#448).
- The window title is emitted through the backend flush, only when it
  changes, and restored on exit via the XTWINOPS title stack (#468).
- Clipboard writes go through the backend flush after the frame bytes; write
  errors no longer `eprintln!` over the UI or abort the frame, and payloads
  over `RunConfig::clipboard_max_bytes` (default 74,994 bytes) are not sent
  (#446).
- tmux is identified from `TMUX` even when `TERM` is `screen-256color`
  (without GNU screen's `STY`) (#446).
- By-value builders are `#[must_use]` (#479): `ContainerStyle`, `Tween`,
  `Keyframes`, `Sequence`, `Stagger`, `Spring`, `WidgetColors` and
  `WidgetTheme` as types, and the `Self`-returning builder methods on
  `Rect`, `Color`, `KeyMap`, `Bar`, `ModalOpts`, widget state types and
  `TestBackend` / `TestSequence`. Discarding a builder call such as
  `style.p(1);` now warns instead of silently doing nothing. `Context`
  widget builders (`ui.text(..).bold();`) and the `Response::on_*`
  callbacks are unchanged. Public functions that can panic document it
  under `# Panics`.
- `slt-wasm` is not released with 0.26.0 (#367): browser support is
  deferred, the crate is `publish = false`, and CI and the release workflow
  no longer build, test or publish it. crates.io keeps slt-wasm 0.25.0
  (with superlighttui 0.25.0); `cargo check -p slt-wasm --target
  wasm32-unknown-unknown` remains a local check.
- Internal structure (no public path changes): the run loop moved from
  `lib.rs` into `runtime/`, `terminal.rs` split into responsibility
  submodules, widget state and method files share one family taxonomy
  (`src/widgets/<family>.rs` and `src/context/widgets/<family>.rs`), and
  `include!()` wiring became real submodules. CI asserts rendered terminal
  output in tmux, adds a Windows ConPTY smoke test, and runs clippy on all
  targets with warnings denied.

### Deprecated

- `_with` / `_colored` variants that did not mean "plus a closure" / "plus
  `&WidgetColors`" (#460): `button_with`, `button_colored`, `slider_with`,
  `grid_with`, `separator_colored`, `badge_colored`, `stat_colored`,
  `progress_bar_colored`, `line_chart_colored`, `area_chart_colored` and
  `help_colored`, in favour of the builder methods above. Each forward
  renders the same buffer as its replacement.
- `use_state_named` / `use_state_named_default`, in favour of
  `use_state_keyed` / `use_state_keyed_default` (#463).
- `ModalOptions` is renamed `ModalOpts`, and `Context::modal_at` /
  `modal_at_offset` are deprecated in favour of
  `modal_with(ModalOpts::new().anchor(a).offset(dx, dy), f)` (#462).
- `TextInputState::validate` is renamed `TextInputState::validate_now`
  (#461). On `FormField`, `validate` attaches a validator; on
  `TextInputState` it ran immediately, so copied code silently changed
  meaning. The old name remains as a deprecated alias.
- The `Context` "modify the last text" modifiers (`bold`, `dim`, `italic`,
  `underline`, `reversed`, `strikethrough`, `fg`, `bg`, `gradient`,
  `gradient_stops_f64`, `bg_gradient`, `bg_gradient_stops_f64`,
  `group_hover_fg`, `group_hover_bg`, `wrap`, `truncate`, `grow`, `align`,
  `text_center`, `text_right`, `w`, `h`, `min_w`, `max_w`, `min_h`, `max_h`,
  `m`, `mx`, `my`, `mt`, `mr`, `mb`, `ml`, `with`, `with_if`) in favour of the
  same methods on `Text` (#457). They keep their 0.25 behaviour, including
  silently doing nothing after a non-text widget, and will be removed in the
  next breaking release.
- the public `ListState::selected` and `TableState::selected`
  fields (#455). They hold a view index, so `list.remove_item(list.selected)`
  removed a different item while a filter (or, for tables, a sort) was active.
  Use the accessors above; the fields become private in a later release.

### Removed

- Items deprecated in 0.20 - 0.22 (#463): `ContainerBuilder::pad`,
  `min_width`, `max_width`, `min_height`, `max_height`; `Context::col_gap`,
  `row_gap`, `key_seq`, `code_block_lang`, `code_block_numbered`,
  `code_block_numbered_lang`, `use_state_named_with`, `use_memo_ref`,
  `gradient_stops`, `bg_gradient_stops`; `FilePickerState::selected`;
  `ScrollState::progress`; `FormState::validate`; `AppState::fps`; the `f32`
  `Color::{luminance, blend, lighten, darken, contrast_ratio, from_hsl,
  from_hsv, rotate_hue}` and `Theme::overlay`. docs/reference/migration.md lists each
  replacement.

### Fixed

- Under tmux older than 3.5 (detected from `TERM_PROGRAM_VERSION`, or tmux
  with an unknown version), width-conservative mode emits VS16 emoji such as
  `❤️` without U+FE0F (text presentation) and keeps the blank fill for the
  buffer's second column. Those tmux versions widen a VS16 cluster but mark
  its padding cell one column too far right (fixed upstream in tmux 3.5), so
  every redraw shifted the rest of the row by one column. tmux 3.5 and later,
  and `width_conservative(false)`, keep the emoji presentation (#441).
- Border titles are truncated by grapheme cluster with the frame's
  ambiguous-width setting (`RunConfig::ambiguous_wide`, #449) instead of per
  `char` with the Unicode default, so a title never splits a cluster and
  never overruns the corner on CJK-configured terminals (#494).
- Inserting into a `max_length`-limited `text_input` / `textarea` now keeps
  the longest prefix whose resulting text fits even when inserted text joins
  the graphemes around the cursor (ZWJ emoji sequences, conjoining Hangul
  jamo, CR+LF, Indic conjuncts) (#496). The old search only examined a fixed
  window of `budget + 2` clusters and could drop text that fits.
- `list` and unpaged `table` showed a selection below the viewport off
  screen, and clicks mapped to the wrong row once scrolled; clicks now map
  to `offset + row` (below the header for tables) (#487).
- `menu_bar`: a click on another title in the same frame in which hover
  switches the open dropdown to it is now handled like any click on that
  title (it opens and stays open) instead of being skipped and left
  unconsumed for widgets and `raw_events` (#459).
- The modal focus trap no longer leaves focus on a disabled slot: when the
  modal opens (or focus was clamped into it) on a disabled widget, focus moves
  to the next enabled slot inside the modal, and Tab / Shift+Tab keep skipping
  disabled slots. A modal whose slots are all disabled focuses nothing and
  Tab stays a no-op inside it (#458).
- The built-in text selection works on any text, including top-level
  `ui.text` outside containers (#445). A selection that starts inside a
  `scrollable` is kept in content coordinates, so the highlight stays on its
  text while the region scrolls (rows scrolled out of view stay selected but
  are not drawn), and dragging onto or past the region's top or bottom row
  auto-scrolls it one step per frame. Copying still reads the visible part of
  the selection only.
- Dragging a split handle, a scrollbar thumb, or any widget that consumes the
  press no longer highlights text or overwrites the clipboard over OSC 52
  (#438). The selection tracker skips consumed events, and a consumed press
  keeps it idle until the release even when later drags leave the widget.
  Clipboard writes now go through the terminal backend's own output stream,
  ordered with the frame bytes.
- Nested scrollables chain the wheel (#440): once an inner scrollable reaches
  its end, further wheel events over it scroll the enclosing scrollable
  instead of being swallowed. Each event goes to the innermost region on its
  axis that can still move, so a burst fills the inner region and spills the
  rest outward. Events no region can absorb stay unconsumed for frame-global
  wheel helpers.
- Split-pane and scrollbar drags no longer stick to the pointer when the
  release is lost: they end on terminal focus loss, on resize, on a press
  elsewhere and on motion reported without a held button (#442).
- Typing after a plain click in a `text_input` or `textarea` no longer drops
  the first character (#465 follow-up). The click left an empty
  `anchor == cursor` selection, the first typed character grew it into a
  one-character selection and the second replaced it (`abc` became `bc`).
  `set_selection(a, a)` now clears the selection on both states, and typing
  or deleting drops an empty anchor (also left by a drag or Shift+arrow back
  to its start).
- Wide emoji clusters that terminals measure inconsistently (VS16, ZWJ,
  skin-tone modifiers, regional-indicator flags) are no longer padded with a
  literal space (#441): terminals that advance two columns (tmux 3.5a, the
  Unicode-conformant behaviour) shifted the rest of the row and left stale
  glyphs on the next update. The flush blanks the cluster's columns, draws
  it from its own column and positions the next cell explicitly.
- A grapheme that starts with a control code point (a lone C0 / DEL / C1, or
  CR LF) normalizes to exactly one U+FFFD, and clusters wider than two
  columns are cleared and extended as one unit (#484). Both cases left an
  orphan continuation cell, so the previous frame's glyph stayed on screen.

### Performance

- Frame kernel, buffer and flush rebuilt (#483-#486, #489, #493, #495): each
  grapheme is normalized once on the cell-write path and printable ASCII
  skips segmentation, bidi and normalization (#484); the buffer tracks the
  written span of every row, so `reset` re-blanks only those spans (#485)
  and the flush compares only written spans instead of hashing every cell
  of both buffers (#486); container backgrounds are filled in bulk instead
  of one `set_string` per cell (#493); narrow non-ASCII glyphs such as box
  drawing overwrite in place; `Cell` equality compares short symbols inline;
  and the frame is assembled by a hand-rolled CSI writer into one reused
  buffer and handed to the sink with one `write_all`, instead of a
  `queue!` / `write!` per escape (#495). Each updated frame writes one SGR
  reset per site instead of two (#489): the one-cell frame drops from 44 to
  36 bytes. These changes, plus the allocation and text work below, take
  the matched-harness frame from 1.7-3.5x slower than ratatui 0.30.2 in
  v0.25.0 to faster on every workload (see Highlights).
- Textarea undo memory scales with edit size (#415): 150 one-byte edits of
  a 1 MB document at the default cap of 100 retain 1.59 MB instead of
  156 MB (cap 8: 1.57 MB instead of 12.5 MB), and 100 Backspaces in a 1 MB
  `text_input` retain 1.0 MB instead of 100 MB. Undo / redo on a 1 MB
  document take about half the time (ASCII undo 1.40 -> 0.59 ms) because
  they apply one record instead of cloning the document; a 100 KB paste into
  it makes 26,897 instead of 51,283 allocations (p50 1.00 -> 0.77 ms).
- A soft-wrapped textarea reuses its wrap layout across frames while the
  text and width are unchanged (#415): an idle frame of a wrapped 1 MB
  document drops from 12.8 ms (ASCII) / 5.9 ms (CJK) to ~0.08 ms. Matched
  runs at v0.23 / v0.24 / v0.25 show no v0.24 wrapped-idle regression; the
  cost was the per-frame whole-document wrap. Details in
  docs/internals/performance.md "Textarea undo history and large
  documents".
- The layout tree's storage is reused across frames (#488): containers get
  their `children` vectors back from a `FrameState`-owned arena and text
  nodes reuse their payload boxes, flexbox scratch for containers over 16
  children comes from a per-thread pool, and `LayoutNode` shrank from 368 to
  336 bytes. Retained storage is trimmed after 120 consecutive frames that
  use much less of it. Steady-state allocations per frame (matched harness,
  `bench/ratatui-compare`): dashboard 200x60 54 → 24 calls and 27,664 →
  984 requested bytes (ratatui 0.30.2: 79 / 8,445), 60 nested boxes 285 →
  136 and 168,254 → 11,902 B (ratatui: 273 / 45,965), 10k `ui.list` 109 →
  51, table 1000x6 129 → 61. Frame time drops 1–11% (dashboard 15.3 → 13.6
  µs, table 177 → 169 µs, nested 182 → 180 µs; 5-round interleaved A/B
  medians).
- No allocation of SLT's own on the steady-state frame path: container
  commands store their arguments inline instead of boxing them (one
  allocation per container per frame before; `Command` grows from 104 to
  136 bytes, only a rare `title` is boxed), and `ui.list`, `ui.table`,
  separators, progress bars and the virtual-list / pager hints format their
  row text into strings recycled from the previous frame's layout tree (a
  bounded per-session pool). Steady allocations per frame (matched harness):
  10k `ui.list` 51 → 0, table 1000x6 61 → 0 (paged 63 → 0), 60 nested boxes
  136 → 60, dashboard 24 → 21 (984 → 172 B). What remains is text the app
  creates: its `format!` rows, and the `String` that `ui.text` makes from a
  `&str`.
- Mostly-ASCII text with a few non-ASCII glyphs (table rules, list markers,
  dashes, box drawing, CJK) no longer runs the grapheme segmenter and bidi
  class lookups over the whole string: printable-ASCII runs are written in
  bulk, scalars that always form their own grapheme skip segmentation, bidi
  lookups are prefiltered by code-point range, and widths are measured per
  scalar where no width sequence can apply. Exhaustive tests check the
  segmentation and bidi tables these shortcuts rely on, and differential
  proptests check the output against the general path. Border edges are
  drawn as runs. Matched harness, median µs per frame (0.26 base → now;
  ratatui 0.30.2): dashboard 13.2 → 10.3 (110.2), 10k `ui.list` 72.3 → 23.0
  (622.2), table 166.4 → 55.6 (998.2), 60 nested boxes 175.4 → 159.0
  (344.2), idle 13.2 → 10.3 (110.3). Criterion `widget_table_50_rows`
  103.8 → 40.9 µs.
- Each text node's display width (each segment, for rich text) is measured
  once per frame, when the tree is built, and render and caret geometry
  reuse it (#494); before, render measured each plain text twice more and
  each segment once more. Layout's remaining per-grapheme measurements use
  the shared printable-ASCII fast path.
- Smaller release binaries (#491): `ContainerBuilder::col` / `row` / `line`,
  the `Context` row/col helpers, `line_wrap` and `button_colored` keep only a
  thin generic shim per closure or label type, the frame kernel takes the
  frame closure as `dyn` (one copy for native, accessible and test runs), and
  the F12 debug bar no longer links float formatting (identical output).
  Stripped release sizes on aarch64 macOS: hello-world 1,198,888 →
  1,164,360 B (−2.9%; ratatui 0.30.2: 553,384 B), `examples/demo` 2,698,200
  → 2,070,704 B (−23%), `examples/widgets_tour` 1,715,256 → 1,466,920 B
  (−14%). Frame time is unchanged within noise. Breakdown, the rejected
  `str_width` change and follow-ups: docs/internals/performance.md "Binary size";
  re-measure with `bash bench/ratatui-compare/size.sh`.
- Programs link only the parts of text handling and graphics they use
  (#491): grapheme segmentation and the `unicode-width` string walk keep one
  out-of-line copy instead of one per codegen unit (printable ASCII is still
  measured inline), and the Kitty / Sixel / iTerm2 flush passes are linked
  only by programs that draw an image. Output is byte-identical. Stripped
  release sizes, aarch64 macOS, default features: hello-world 1,232,400 →
  1,165,744 B (−5.4%), a list / table / gauge dashboard 1,367,208 →
  1,267,480 B (−7.3%; ratatui 0.30.2 equivalent: 759,976 B),
  `examples/demo` −7.7%, `examples/widgets_tour` −9.4%. Frame time is
  unchanged (−1.1% to +1.0% per workload). `bench/ratatui-compare/size.sh`
  now also measures the dashboard and a size profile (`opt-level = "z"`,
  fat LTO, one codegen unit, `panic = "abort"`, `strip`), which takes the
  hello-world to 688,320 B; the recipe and its trade-offs are in
  docs/internals/performance.md "Binary size". Re-measured on the final 0.26.0
  tree (2026-10-18): hello-world 1,149,216 B (ratatui 553,384 B, 2.07x),
  dashboard 1,267,480 B (1.66x).
- `list` and unpaged `table` per-frame work is proportional to the visible
  rows instead of the item count (#487): a 10k-item list at 100x50 drops
  from ~1,875 to ~255 µs and from 20,018 to 109 allocations per frame; a
  1000x6 table at 200x60 from ~995 to ~600 µs (ratatui `Table`: ~1,035 µs)
  and from 9,038 to 129 allocations (matched harness, `bench/ratatui-compare`).
- Table rows are built into one `String` each, with no per-cell `String`, and
  the header and rule no longer clone labels or join per-column strings.
- `ListState::set_items` / `clear_items` release view-index, prefix-sum and
  item-height buffers sized for a much larger previous list (#416): replacing
  100k items with 10 now retains under 1 KB instead of ~1.6 MB.
  `TableState::set_rows` already released them; filter changes keep capacity.

### Security

- `Context::link` (and Markdown links) now only open `http`, `https` and
  `mailto` URLs, rejecting other schemes, whitespace and control characters
  before anything is spawned. Windows opens links via
  `rundll32 url.dll,FileProtocolHandler` instead of the command shell, no
  opener is spawned in SSH/mosh sessions (OSC 8 is still emitted), the
  opener's output is detached, and failures show a warning toast instead of
  writing to stderr. (GHSA-h7r7-gv76-cqqf)

### Docs

- `docs/` is a learning-path information architecture (#480): a numbered
  guide (`guide/01-quick-start.md` to `guide/11-terminal-compatibility.md`),
  `coming-from/web.md` and `coming-from/ratatui.md`, `reference/`,
  `internals/` and `archive/`, moved with `git mv` so history follows. The
  previous-frame rule lives once, in `guide/02-state.md`, and every other
  page links to it. The pre-0.26 flat `docs/*.md` paths are one-line
  redirect stubs, so existing links keep working; translated READMEs are
  compact summaries that link the English guides.
- The v0.25 guides were corrected against the source, and interaction, web
  and terminal-compatibility guides were added (#492). The guides describe
  the default-on mouse and `MouseMode`, the shipped emoji reposition
  (#441), and an experimental subsecond hot-reload pattern
  (`reference/debugging.md`).
- `scripts/check_doc_examples.py` compiles every `rust` fence in README.md,
  `docs/**` and both skill trees with warnings denied; each fence is
  compiled or carries a stated skip reason.
- Layout and display calls in docs and examples no longer carry `let _ =`
  (#456).
- Source comments state invariants instead of release history, public
  functions that can panic document it under `# Panics`, and
  `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features` passes.
- docs/internals/performance.md and `bench/ratatui-compare/README.md`
  record the final matched-harness, allocation and binary-size numbers for
  this release, with method, host and load caveats.
- The browser guide states that `slt-wasm` is deferred in 0.26 (#367): it is
  not published with 0.26.0, and the latest published version is 0.25.0.

## [0.25.0] - 2026-09-09

### Added

- Focus-following scroll containers (#435), including nested axes, clipped
  parents, modal forms, resize and variable field heights. Tiny viewports prefer
  the caret. `ScrollState::follow_focus` opts out without changing the run API.
- `FormFieldResponse` / `Context::form_field_response`, plus full previous-frame
  `focused_layout_rect` and `measured_layout_rect` queries. Existing chaining
  calls and clipped `Response.rect` hit semantics remain available.
- Focus/scroll regressions, a native PTY Tab/edit handshake and compiled browser
  form navigation tests covering the shared frame path.

### Fixed

- Unique initial focus and accurate gain/loss edges for Tab, late requests and
  modulo-resolved slots. Shift+Tab no longer accepts an input completion.
- Input after a Tab group is queued in order for the next frame, preventing
  fast navigation/typing or navigation/Enter batches from targeting the old
  widget. `AppState` and `TestBackend` expose `has_pending_input` for custom loops.
  Native termination controls remain responsive while input is queued; async
  channel closure drains received input without extending shutdown with new keys.
- Screen focus restoration no longer overwrites Tab/mouse requests or activates
  the wrong button when returning from a screen with a different widget count.
- Modal focus no longer jumps when background slots disappear; settled lower
  modals stay inert, and closing a modal restores the background request.
- Scroll feedback uses state identity instead of unstable declaration/hit IDs.
  Unrelated widget insertions, overlays and raw scrollers cannot rebind bounds.
- Fresh layout bounds clamp scroll offsets after content shrink; scroll arithmetic
  saturates for extreme public offsets and amounts.
- Error-boundary rollback restores focus metadata and drops phantom names/scopes.
- Withhold stale caret metadata during focus transitions so an IME composition
  starting immediately after Tab cannot briefly expose masked input at the
  previous plain field. A compiled browser observer checks transient DOM paints.
- Publication verification uses fresh targets outside the dependency-cache tree
  to avoid generated package paths confusing cache cleanup (#434).

### Docs

- Document focus-follow opt-out, full versus clipped geometry, offset feedback
  timing and the v0.25 migration contract while retaining existing examples.

## [0.24.0] - 2026-09-05

### Added

- **Browser runtime and example** (#403-#409): portable clocks, fresh-frame DOM
  rendering, stable cell geometry, pointer capture, composed text and paste,
  owned teardown, failure reporting, and `WasmOptions` with explicit RAF pacing.
  The standalone Rust browser example is checked by compiled WASM tests and
  trusted Playwright interactions. See `docs/WASM.md` for tested capabilities
  and the remaining physical IME/browser validation boundary.
- **Visible, privacy-aware IME preedit** (#407): browser composition preview
  follows the actual rendered caret without editing application state until
  commit. Explicit masked-caret metadata suppresses plaintext preedit, including
  mask changes queued before the next frame. Combining and ZWJ caret anchors
  use grapheme offsets rather than scalar counts.
- **Bounded custom drawing** (#417): `CanvasError`, fallible Canvas construction,
  layer and label limits, `try_canvas`, and reusable `canvas_with` storage.
- **Useful frame diagnostics and test time** (#377, #378): wall-clock FPS,
  frame/render/flush durations, advancing headless frame ticks, deterministic
  `TestBackend::advance_time`, and the public buffer cursor-position getter.
- **Executable documentation and release checks** (#401, #410, #414): maintained
  Markdown recipes compile with declared features; browser tests and workspace
  packaging run in CI. Companion publication is mandatory for a combined
  release, followed by an exact registry-only browser consumer and docs checks.

### Fixed

- **Unix input burst liveness** (#432): built-in loops use an owned nonblocking
  terminal descriptor and retained readiness instead of the affected upstream
  event-source path. Full read boundaries, partial sequences, resize ordering,
  cancellation, inherited stdio flags and session teardown are regression-tested.
  Published native consumers run the original unsplit fixture without rescue
  input; a separate caller-owned Crossterm loop is not patched by SLT.
- **Runtime lifetime and geometry** (#368, #376, #383-#386): zero-size async
  messages survive recovery, custom frame events preserve hover and invalidate
  resized hit areas, recoverable/background panics do not dismantle the UI,
  inline mouse coordinates are local, and bottom-anchored scrollback stays
  permanent across dynamic redraws and quit.
- **Unicode and ordered editing** (#370-#374, #421-#423): malformed hex input is
  rejected without UTF-8 slicing panics; narrow CJK fields, mixed key/paste
  batches, current wrap maps, grapheme insertion limits, visual caret affinity,
  autocomplete dismissal, and rejected-paste undo follow their contracts.
- **Layout and custom drawing** (#392-#396, #427, #428): alignment moves complete
  subtrees, wrapped height propagates through nested containers, clipping keeps
  cell positions and whole graphemes, precomputed drawing applies source offsets,
  out-of-bounds suffix writes are harmless, and wrapped gradients remain visible.
- **Collections and interaction** (#375, #424-#426, #429-#431): modal background
  selection is blocked, filtered virtual views and row heights remain coherent,
  percentages use the actual parent budget, splitters use their own divider and
  unclipped geometry, wheel routing follows the requested axis, and growing
  logs/directories use available viewport space.
- **Terminal media and queries** (#387-#391, #411-#413): one capability policy
  controls preparation and emission, Kitty deletion and source identity are
  coherent, clipped media uses a valid crop/fallback, query input is replayed,
  CSI replies terminate correctly, DA2 identity is not a graphics acknowledgment,
  and leaving extended underline does not underline plain text. Windows uses
  conservative query-free capability fallbacks rather than consuming console
  records during raw probes.
- **Charts, animation and API** (#381, #382, #397-#400): relaxed handle trait
  bounds, self-contained C++ highlighting, invisible zero bars, correctly placed
  histogram endpoints, cell-width-aware legends, and idempotent Spring completion.

### Performance

- Async idle pacing respects configured deadlines; unused task registries no
  longer allocate cancellation channels per frame (#369, #379).
- Feedback/event scratch is reclaimed, idle scroll discovery is linear, and
  collection append and prefix navigation avoid unnecessary whole-view work
  (#380, #402, #416, #420).
- Textarea bulk insertion and viewport work reduce transient copies and scans;
  bounded full-document undo snapshots remain intentionally unchanged (#415).
- Canvas storage and encoded media reuse reduce allocation volume. Equal-size
  redraw reuses capacity without skipping resume invalidation (#417-#419).
- Histograms use finite-value linear passes and sequences cache duration sums.
  `cached` remains diagnostics-only; no callback skipping or reactive tree was
  introduced. `docs/PERFORMANCE.md` records workload-specific measurements,
  regressions, and no-change decisions rather than a blanket speedup claim.

### Compatibility

- Rust 2024 and MSRV 1.88 are unchanged. Native default features are unchanged;
  browser clock dependencies are target-specific.
- General bar datasets retain ordinal placement; numeric histogram ticks are
  separate. Existing browser entry points remain default wrappers.
- Headless ticks now advance as documented. Tests needing a fixed clock should
  use `advance_time(Duration::ZERO)` and advance it explicitly.
- Native input ownership is one-way: after event polling/reading begins,
  raw terminal queries are refused to preserve queued and partial input.
  Startup probes still work; late clipboard reads return `None`, and metrics
  use ioctl, cached values, or conservative fallbacks.
- Fatal Unix input errors, including an ambiguous cursor-query timeout, prevent
  further native input in the process. Restart rather than retrying on a stream
  whose delayed replies can no longer be matched safely. Normal session stops
  release resources and can be followed by another session.
- Browser synthetic composition tests do not establish physical OS IME,
  mobile keyboard or native context-menu compatibility. The supported boundary
  and remaining manual checks are documented in `docs/WASM.md`.

## [0.23.0] - 2026-08-23

This release hardens the native terminal runtime, makes long-lived state and
async work explicitly bounded, closes rendering correctness gaps across Unicode
and graphics protocols, and aligns the public API, examples, docs, and release
automation for the next development cycle.

### Added

- **Owned async lifecycle** (#315, #321, #334) — `run_async*` now returns an
  `AsyncRunHandle` with cancellation and joining, while `AsyncSender` provides
  wake-aware bounded message delivery and a per-frame processing budget.
- **Observable async tasks** (#343) — context tasks expose completed, cancelled,
  and panicked outcomes, promptly reap join handles, and bound exclusive-task
  history.
- **Fallible file-picker scans** (#318, #319) — directory scans report operation
  and error details, can be retried, cache metadata used by sorting, and render
  only the visible viewport.
- **Safe raw-draw paths** (#53, #340) — `draw_precomputed` accepts borrowed
  frame-local data without a deferred `'static` closure, and
  `draw_with_fallback` contains renderer panics inside the affected region.
- **Explicit numeric options** (#347) — `SliderOpts` and finite-value policies
  make numeric input and visualization bounds predictable.

### Changed

- **Collection state invariants** (#344-#349) — rich logs use bounded `VecDeque`
  storage, cache-coupled collections mutate through coherent APIs, selection
  states clamp after data changes, table pagination uses absolute row indices,
  and text editing follows grapheme, shortcut, paste, and CRLF boundaries.
- **Terminal ownership model** (#316, #325, #327, #329-#337) — input probing is
  non-blocking, raw mode and panic hooks are session-scoped, custom backends do
  not mutate process terminal state, frame pacing covers the full loop, zero-size
  terminals still poll events, and tmux, GNU screen, Zellij, SSH, inline, and
  static-output behavior use explicit protocol policies.
- **Rust and dependency baseline** (#360) — retained Rust 2024 and MSRV 1.88,
  adopted stable integer square root, upgraded `notify`, `toml`, and `criterion`,
  refreshed compatible lockfile dependencies, and completed TypeScript/TSX
  tree-sitter query composition. Crossterm remains on 0.28 deliberately for the
  validated backend contract.
- **Public state encapsulation** (#345, #346) — cache-sensitive fields are
  private and exposed through mutation/accessor methods documented in the
  migration guide. `slider_with_step` remains as a deprecated compatibility
  shim for the new `SliderOpts` API.

### Fixed

- **Terminal queries and graphics lifecycle** (#316, #329, #353) — bounded
  capability replies no longer consume the first key or leave a reader thread;
  sprixel erase/repaint state, Sixel payload limits, iTerm sizing, and protocol
  cleanup are deterministic.
- **Terminal geometry and output** (#317, #330-#337) — inline vertical resize,
  scrollback anchoring, final static-log draining, exact no-modifier bindings,
  disconnected async exit, and whole-loop FPS accounting now match their API
  contracts.
- **Hook and panic atomicity** (#338-#343) — screen instances own independent
  hook namespaces, theme-watch notifications are coalesced, deferred clipping is
  restored on panic, memo initialization is transactional, and extreme gaps
  saturate safely.
- **Buffer and viewport safety** (#350-#355) — nested clips intersect on both
  axes, raw-draw source coordinates follow the clipped viewport, buffer
  construction and resize are checked, origin-mismatched diffs force bounded
  redraws, controls are sanitized, graphemes are atomic, and full-line bidi
  reordering preserves styles and links.
- **Syntax and display contracts** (#356, #357) — syntax colors follow the active
  theme, bounded prepared-output caches invalidate by theme, media preparation is
  reused, and fixed-size visualization responses report their real outer rect.
- **Animation, style, and charts** (#347, #359, #361, #362) — completion
  callbacks fire once per lifecycle, non-finite color math follows a defined
  zero policy, gradients preserve grapheme cell widths and exact endpoints,
  linked wrapped text retains URLs, and chart, treemap, canvas, gauge, and label
  rendering respect terminal cell widths and finite ranges.
- **Context injection examples** (#281) — shared-context examples take an owned
  snapshot before later mutable UI calls, avoiding overlapping borrows.
- **Theme watcher source filtering** (#314, #339) — hot reload ignores sibling
  and same-content events while a capacity-one channel coalesces bursts without
  unbounded memory growth.

### Performance

- **Bounded long-lived memory** (#319, #337, #339, #343-#345) — file-picker
  work is viewport-limited, static output drains incrementally, watch/task
  queues are bounded, rich-log front eviction is O(1), and exclusive histories
  and syntax/media caches have explicit caps.
- **Rendering hot paths** (#351, #354, #356) — layout arithmetic reuses scratch
  storage, canvas label overlays are grapheme-aware, and prepared syntax output
  avoids repeated parsing for stable content/theme keys.

### Docs

- **Install and API parity** (#294, #358) — README install snippets, localized
  guides, migration notes, state APIs, backend caveats, examples, demos, and the
  SLT skills now describe the actual 0.23.0 surface.
- **Rustdoc audit follow-up** (#244) — status widgets, gauge families,
  animation links, state-access panic contracts, and consuming builders now
  have complete, checked documentation.
- **Release evidence** (#358) — CI adds native terminal-multiplexer smoke tests,
  public API audit contracts, registered-example checks, package/registry smoke
  scripts, Node 24 actions, and release recovery checks. Tag releases publish
  `superlighttui`; `slt-wasm` publishing is opt-in for this cycle.

## [0.22.3] - 2026-07-31

Patch release preventing mixed terminal frames during screen navigation,
correcting the documented navigation API, and resolving two RustSec findings.

### Fixed

- **Single-view screen transitions** (#307) — `push_screen`, `pop_screen`, and
  `reset_screen` still update `ScreenState` when the active closure returns,
  but the transition frame now finishes rendering only its source screen. The
  destination starts on the next frame, so both views cannot be composed into
  one terminal buffer.
- **Nested screen navigation isolation** (#307) — deferred navigation is scoped
  to the exact active `screen(...)` closure, preventing an inner screen from
  draining or applying an outer screen's request to the wrong `ScreenState`.
- **Invalid navigation diagnostics** (#307) — calling screen-navigation helpers
  outside an active `screen(...)` closure now fails immediately with guidance
  to mutate `ScreenState` directly instead of silently targeting a later screen.
- **RustSec dependency findings** (#305, #306) — updated `crossbeam-epoch` for
  RUSTSEC-2026-0204 and `anyhow` for RUSTSEC-2026-0190.

### Docs

- **Screen navigation patterns** (#283, #307) — examples now use
  `ui.push_screen(...)`, `ui.pop_screen()`, and `ui.reset_screen()`, and document
  the source-frame/destination-frame transition contract.

## [0.22.2] - 2026-06-28

Patch release preparation focused on terminal safety, browser backend lifecycle,
state cleanup, API consistency, release gates, and documentation parity.

### Changed

- **Color API f64 replacements** (#286) — added `*_f64` public replacements for
  color math, theme overlays, text gradient stops, and `AppState::fps_f64`.
  Existing `f32` methods remain as deprecated compatibility aliases.
- **Release workflow hardening** (#292) — tag releases now run the full blocking
  gate before publishing, including examples, no-default-features, WASM,
  feature-combination, typos, audit, and deny checks.
- **Ordered crate publishing** (#292) — `release.yml` publishes
  `superlighttui` first, waits for the crates.io index to expose the tag
  version, then publishes `slt-wasm` against that exact dependency version.
- **Workspace gate coverage** (#293) — `slt-wasm` is now part of the default
  workspace members, CI runs WASM clippy/tests, and a `wasm-pack` browser smoke
  verifies DOM mount/flush/dispose behavior.
- **WASM feature wiring** (#293) — `slt-wasm` now exposes a default `bidi`
  feature that forwards to `superlighttui/bidi`, keeping browser text behavior
  aligned with the native default build.

### Fixed

- **Explicit color depth is authoritative** (#284) — terminal foreground and
  background SGR are emitted by SLT directly, so `NO_COLOR` affects only
  `ColorDepth::detect()` and no longer overrides explicit `TrueColor` output.
- **Hermetic terminal tests** (#285) — terminal capability probes are TTY-guarded
  and suspend/resume tests use in-process writers instead of touching real
  stdout.
- **WASM runtime lifecycle** (#287) — browser event listeners and animation
  frames are owned by `WasmAppHandle`, with `dispose()`/`Drop` cleanup.
- **Async task cleanup** (#288, #297) — background task registries and async
  validators now abort superseded or dropped tasks, and async run loops exit
  when the input channel disconnects.
- **Terminal graphics gating** (#289, #301) — Kitty, Sixel, and iTerm probing and
  emission now respect TTY and tmux/screen guards unless explicitly forced.
- **Terminal teardown safety** (#290, #296) — panic, normal exit, and Unix
  suspend/resume share the same cleanup path, including focus and Kitty keyboard
  state.
- **Escape sanitization** (#291, #300) — terminal titles and static scrollback
  output sanitize control bytes before emitting OSC/static text.
- **Overflow hardening** (#295) — rect edges and timer scheduling use saturating
  or elapsed-time arithmetic instead of overflowing additions.
- **Dynamic state cleanup APIs** (#302) — keyed state, inactive screen focus
  state, and inactive modes can now be removed or retained by callers.
- **Variable-height list cache cleanup** (#303) — `ListState::set_items` truncates
  stale item heights when the item list shrinks.
- **WASM parity fixes** (#298) — DOM mouse/wheel modifiers map into SLT
  modifiers, and underline plus strikethrough CSS is emitted together.
- **MSRV clippy cleanliness** (#299) — modernized format arguments that were
  reported by `cargo +1.88 clippy --all-features -- -D warnings`.
- **Release version coordination** (#292) — bumped both published crates to
  `0.22.2` and updated the `slt-wasm -> superlighttui` dependency requirement.

### Docs

- **README install snippet** (#294) — updated the copy-paste dependency version
  from `0.21` to `0.22.2`.
- **Examples guide parity** (#294) — `docs/EXAMPLES.md` now lists only explicit
  `[[example]]` targets as `cargo run --example ...` commands and routes
  source-only demos through their tour binaries.

## [0.22.1] - 2026-06-22

Patch release closing two community issues (#278, #279). Additive only — no
existing public items changed.

### Added

- **Navigate from inside `ui.screen(...)` closures** (#279) — new
  `Context::push_screen(name)`, `Context::pop_screen()`, and
  `Context::reset_screen()`. Each records a deferred navigation that is applied
  to the active `ScreenState` the moment the closure returns. Previously the
  only way to navigate was to mutate the `ScreenState` outside the closure:
  calling `screens.push(...)` *inside* it does not compile, because
  `screen(...)` holds a `&mut ScreenState` borrow for the closure's duration.
- **Public crossterm backend for custom render loops** (#278) — `Terminal`,
  `InlineTerminal`, and `event::from_crossterm` are now `pub`, and the
  `crossterm` crate is re-exported as `slt::crossterm`. External integrations
  can drive SLT's render pipeline with their own event loop — the way ratatui
  exposes `CrosstermBackend` — without reimplementing the backend or risking a
  mismatched crossterm version.

### Fixed

- **`docs/COMPLETE_REFERENCE.md` §6.5** — the screen-navigation example no
  longer shows the non-compiling `screens.push(...)`-inside-closure pattern; it
  now uses `ui.push_screen(...)` / `ui.pop_screen()`.

## [0.22.0] - 2026-06-11

Rust modernization and optimization release. No new public widgets or features —
this cycle migrates the crate to the 2024 edition, adopts let-chains across the
core, tightens the lint posture, removes a dead dependency, memoizes layout
intrinsic sizing, and fixes a measured rendering regression. The public API
surface is unchanged.

### Changed

- **Edition 2024** — both `superlighttui` and `slt-wasm` now build on the 2024
  edition.
- **MSRV 1.85 → 1.88** — the core adopts let-chains (`if let … && let …`,
  flattening ~50 nested if-let sites across the codebase), stabilized in Rust
  1.88.0. The CI MSRV gate and docs are pinned to 1.88 accordingly. (MSRV bumps
  are permitted in minor releases per the MSRV policy.)
- **Workspace lints** — shared `[workspace.lints]` config (`rust_2018_idioms`,
  rustdoc broken/private intra-doc links), opted into by both packages via
  `[lints] workspace = true`. Library-only hygiene lints (`missing_docs`,
  `unreachable_pub`, clippy `unwrap_in_result`/`unwrap_used`/`dbg_macro`/
  `print_stdout`/`print_stderr`, and the cfg-conditional `unsafe_code` policy)
  stay as lib-target inner attributes in both `lib.rs` files, since `[lints]`
  is package-scoped and would otherwise fire on examples and integration tests.
  `cargo clippy --all-features --all-targets -- -D warnings` is now clean.
- **`unicode-segmentation` bound relaxed** — `>=1.0, <1.13` → `1`; the upper
  bound only existed to keep the dropped 1.81 MSRV gate green.
- **Error impls on `core::error::Error`** — `ColorParseError` and
  `ThemeLoadError` now implement `core::error::Error` (drop-in; `std::error::
  Error` is the same trait re-exported).
- **`OnceLock` → `LazyLock`** where initialization is a plain constant
  (`SEP_LINE`); fallible tree-sitter configs stay on `OnceLock`.

### Removed

- **`indexmap` direct dependency** — it had zero uses in `src/`; the manifest
  entry existed only as an MSRV-compatibility version pin for the transitive
  copy pulled by `toml` (`serde`/`theme-watch` features). Resolved dependency
  tree shrinks from 13 → 10 crates with `default-features = false` and
  28 → 25 with default features (vs 68 for a ratatui + crossterm app).

### Fixed

- **Startup deadlock on terminals that never answer capability probes** — the
  DA1/DA2, Kitty-graphics, XTGETTCAP, DECRQM, and OSC reply readers gated a
  blocking `stdin` read behind `crossterm::event::poll()`, which reports
  crossterm's *internal event queue*, not raw-descriptor readability — and
  crossterm's poller consumes bytes from the same descriptor. On hosts that
  answer nothing (detached tmux panes, `script`/CI PTY wrappers), applications
  hung forever on a blank alternate screen before the first frame, and typed
  keys were swallowed instead of unblocking the read. Replies are now pumped
  through a dedicated reader thread and awaited with `recv_timeout`, so every
  probe is hard-bounded by its documented budget (≤180 ms total at startup)
  regardless of host behavior. Residual on fully silent hosts: the parked
  reader can swallow at most one byte of typeahead — bounded, versus the
  previous unbounded hang. Affects `run()` startup, `detect_color_scheme`,
  `read_clipboard`, and the Kitty cell-size query.

### Perf

- **Layout intrinsic-size memoization** — `min_width` / `min_height` /
  `min_height_for_width` recursed over the entire subtree at every ancestor
  level each frame (O(nodes × depth)). They are now memoized per node per
  frame via `Cell` fields on `LayoutNode`, invalidated at the
  `resolve_axis_specs` points (row and column passes) where a Pct/Ratio
  constraint resolves mid-layout.
  Output is byte-identical (regression tests + full proptest suite); a new
  `layout_deep_tree_120x40` bench (14-level nested panels) tracks the
  asymptotic win.
- **`dim_buffer_around` / `dim_entire_buffer` rewrite** — the modal dimming
  strips now OR the `DIM` modifier over contiguous buffer-row slices instead
  of per-cell `get_mut` with bounds asserts. All `v020_perf_audit` dim arms
  improved (small modal 61.9 → 53.5 µs, large modal 59.2 → 48.2 µs, full scan
  106.4 → 55.0 µs at 200×60 on the reference machine), fixing a measured
  regression from the original strip optimization (#228).
- Audited the double-buffer line-hash path for redundant re-hashing of the
  previous buffer: the existing `line_dirty` tracking already makes the second
  `recompute_line_hashes` call near-free in steady state (verified by
  `flush/static_200x60` at ~114 ns); no change needed.

### Docs

- **Lightness claims corrected to measured reality** — the "Dependencies: 2"
  claim in `COMPETITIVE_ANALYSIS.md` was false and is replaced with measured
  numbers (4 direct required deps; 25 resolved with default features vs 68 for
  ratatui + crossterm). README taglines (all languages), `FEATURES.md`, and
  `DESIGN_PRINCIPLES.md` now frame "light" as dependency footprint + API
  surface, and explicitly do not claim a smaller stripped binary (a minimal
  SLT hello is ~1.45× ratatui's) or faster cold build.
- **docs.rs feature badges** — 36 `#[cfg_attr(docsrs, doc(cfg(feature =
  "…")))]` annotations added so every public feature-gated item (entry points,
  `PtyBackend`, `TaskHandle`, `ThemeWatcher`, syntax/image/qrcode widgets, …)
  shows its required feature on docs.rs.
- `#[must_use]` added to `ThemeBuilder` and `EventBuilder` (the remaining
  builders and `Response` already carried it).

### Internal

- Edition-2024 fallout: `std::env::set_var` is now `unsafe`, so the
  `#![forbid(unsafe_code)]` policy became cfg-conditional — `forbid` for every
  shipping build, `deny` with two audited, mutex-serialized exemptions in
  `#[cfg(test)]` env helpers. The published library remains 100% safe code.
- RPIT precise-capture (`+ use<>`) on `Rect::rows()` / `Rect::positions()`;
  `expr_2021` → `expr` macro fragment in the internal `flush_run!` macro.
- 17 never-public `Terminal` / `InlineTerminal` / `KittyImageManager` /
  `SelectionState` methods downgraded `pub` → `pub(crate)` (flagged by
  `unreachable_pub`; none were reachable outside the crate).

## [0.21.1] - 2026-05-30

Interaction-signal completeness, API ergonomics, WASM parity, perf, and
published-crate hygiene. This release closes the post-0.21.0 competitive-gap
audit: every confirmed additive (non-breaking) gap is implemented. Headline —
the widgets that assembled their `Response` by hand (`text_input` / `slider` /
`number_input`) now report focus edges; `Response` gains `submitted` /
`double_clicked` / `scroll_delta` plus chainable callbacks; ergonomic
`Color` / gradient / `KeyMap` / focus-traversal / measurement APIs; WASM DOM
diffing and input-event parity; sprixel / resize / sync-output perf; and the
published crate no longer ships agent/CI scaffolding.

### Added

- **Response interaction signals** — `Response::submitted` (Enter in a focused
  single-line `text_input`), `Response::double_clicked` (two same-cell left
  clicks within ~400ms; the second still reports `clicked`), and
  `Response::scroll_delta: i32` (hover-gated net wheel delta, so a chart/canvas
  can scroll or zoom locally). Chainable callbacks `on_click` / `on_changed` /
  `on_focus` / `on_submit` / `on_double_click`, each taking `&mut Context`.
- **Focus edges for hand-assembled widgets** — `text_input`, `slider`, and
  `number_input` now populate `gained_focus` / `lost_focus` via a shared
  `focus_transitions` helper (closes the #208 follow-up that left those three
  always-false).
- **Programmatic focus traversal** — `Context::focus_next` / `focus_prev`
  (modal-trap aware, equivalent to Tab / Shift+Tab) and group-scoped
  `focus_next_in_group` / `focus_prev_in_group` for a panel-local focus trap
  without a modal.
- **Ergonomic `Color`** — `From<(u8,u8,u8)>`, `From<[u8;3]>`, `From<u32>`
  (`0xRRGGBB`), and `FromStr` (`#RRGGBB` / `RRGGBB` / `#RGB` / named, with the
  new `ColorParseError`); plus `Color::from_hsl`, `from_hsv`, and `rotate_hue`.
- **Text gradients** — `gradient_stops(&[(f32, Color)])` (multi-stop horizontal,
  auto-sorted, empty = no-op, single = solid) and the background variants
  `bg_gradient` / `bg_gradient_stops`.
- **KeyMap dispatch** (bubbletea `key.Matches` parity) — `Binding::matches`,
  `KeyMap::matched`, and `Context::keymap_match` for declarative key routing.
- **Spinner presets** — `SpinnerPreset` enum + `SpinnerState::moon` / `bounce` /
  `circle` / `points` / `arc` / `toggle` / `arrow` / `preset` / `frame_count`
  (cli-spinners / ratatui-throbber parity); `dots()` / `line()` unchanged.
- **List reorder** — `ListState::move_item(from, to)` and the opt-in
  `Context::list_reorderable` / `list_reorderable_colored`, returning
  `ListResponse` (Deref to `Response`, with `.reordered: Option<(usize, usize)>`);
  Shift+Up/Down or Alt+Up/Down moves the selected item. Plain `list` unchanged.
- **Intrinsic measurement** — `Context::measure_text(text, Option<max_width>)
  -> (width, rows)` using the layout engine's own wrap kernel, and
  `Context::measured_rect(name) -> Option<Rect>` (the rect a named `group`
  occupied on the previous frame).
- **WASM input parity** — `DomBackend::resize` plus mouse-wheel, window-resize,
  focus/blur, and clipboard-paste event wiring (Phase 1-2; native parity).
- **TestBackend query/assertions** — `find_text`, `region` / `assert_region`,
  `assert_styled_contains`, and `snapshot` / `assert_snapshot_eq`
  (unified-diff panic on mismatch).
- **Examples** — a v0.21.1 API tour plus coverage for previously-undemoed
  v0.21.0 widgets (paginator, number_input, variable-height virtual_list,
  scheduler, devtools inspector).

### Changed

- Synchronized-output (BSU/ESU) emission is now gated on a DECRQM `?2026`
  capability probe; silent/headless terminals keep emitting exactly as before
  (only a confirmed-unsupported terminal suppresses the guard).
  `Capabilities::sync_output` is now populated.

### Perf

- **WASM DOM flush** diffs against a previous-frame buffer and mutates only the
  cells that changed (steady-state DOM writes drop toward zero), mirroring the
  native ANSI diff.
- **Sprixel re-blit scan** — replaced the per-frame O(n·m) placement lookup with
  a hashed-key set plus a per-row clean/hash shortcut that skips untouched
  footprint rows.
- **Resize coalescing** — a burst of resize events within one poll batch now
  fires the `Clear(All)` + double realloc + `size()` syscall once at
  end-of-batch using the final size (SIGCONT/resume redraw path unchanged).
- New criterion benches for the kitty image-flush and sprixel re-blit paths.

### Docs

- `read_clipboard` documents the stdin typeahead-swallow concurrency hazard and
  recommended usage.
- Closed the remaining #244 rustdoc gaps (`definition_list` / `divider_text`
  examples, hook `# Panics` sections, Gauge / LineGauge family cross-references).

### Housekeeping

- The published crate no longer ships agent/skill scaffolding, VHS recordings,
  or dev/CI config (`AGENTS.md`, `.agents/`, `.claude/`, `*.tape`, `deny.toml`,
  `_typos.toml`, `.gitignore` — ~140KB of non-library content that leaked into
  the 0.21.0 tarball).
- Removed the orphaned `committed.toml` (its CI gate was dropped in 0.21.0) and
  the stale Commit-Style row from the CI reference table.

## [0.21.0] - 2026-05-29

This release closes the competitive-analysis gap audit versus ratatui / bubbletea / ink — 35 issues spanning new widgets, layout primitives, terminal protocols, async/scheduling, correctness fixes, perf, and a breaking hook/API cleanup. Highlights: flex-wrap + flex-basis, a runtime capability probe with an automatic image-blitter ladder, an iTerm2 OSC 1337 image path, a color picker, paginator, number stepper, variable-height virtual list, external TOML themes with hot-reload, a frame-clock scheduler, in-frame async `spawn`/`poll`, RTL/bidi text reordering, grapheme-cluster-correct wrapping, SIGTSTP/SIGCONT job control, and a devtools inspector.

### Changed (Breaking)

- **`refactor(context)`! — `use_memo` returns a `Memo<T>` handle** (#272) — `Context::use_memo` previously returned `&T`, a live immutable borrow of `&mut Context` that could not be held across later `ui.*` calls — the lone asymmetry in the hook family (`use_state*` already return owned `State<T>` index handles), and exactly the implicit "deref-and-copy-at-call-site" (`*ui.use_memo(...)`) rule LLM-generated code gets wrong. It now returns a `Memo<T>` index handle (re-exported at crate root) that holds **no** borrow of `Context`; read the value on demand with `.get(ui)` (`&T`) / `.copied(ui)` (`T: Copy`). `Memo<T>::get` panics with the same hook-index + expected-type message on a rules-of-hooks violation. The memo slot's internal storage changed from `(D, T)` to a `pub(crate) MemoSlot<T>` (type-erased deps) so the read path needs no `D` re-parameterization. The original `&T`-returning body is preserved verbatim as `use_memo_ref` (see Deprecated). **Migration:** `let x = *ui.use_memo(&d, f);` → `let x = ui.use_memo(&d, f).copied(ui);` (or `.get(ui)` for a reference); callers that cannot migrate immediately can switch to `ui.use_memo_ref(&d, f)` (warns). All in-repo callers migrated to `.copied(ui)`.
- **`feat(widgets-display)`! — `scrollbar()`, `separator()`, `separator_colored()` return real `Response`** (#241) — Resolves `Known v0.21 migration note #2` / `docs/ARCHITECTURE.md` M4 (`no () returns`). `separator()` / `separator_colored()` previously returned `&mut Self` from a legacy text-chain pattern, but the chained `.bold()` / `.fg()` mutators were a no-op (the cached separator string is already finalized), so the misleading chain is dropped in favor of a real `Response` routed through `Context::interaction()`. `scrollbar()` already returned `Response::none()` in v0.20 (#184); it is now routed through the track container's own interaction `Response` so the track hit-test rect is populated, and its receiver changes from `&ScrollState` to `&mut ScrollState` to reserve the click-to-jump / drag-to-scroll extension point (#249) without another breaking change. **Migration:** statement-form `separator` callers (`ui.separator();`) compile unchanged; any `.separator().bold()`-style chains must drop the no-op suffix (none existed in-crate); in-crate example / test / bench statements get `let _ =` to satisfy the `must_use` lint under `-D warnings`. `scrollbar` callers pass `&mut scroll` instead of `&scroll`.
- **`feat(widgets-display)`! — status-family widgets populate `Response` via `Context::interaction()`** (#242) — `badge`, `badge_colored`, `key_hint`, `stat`, `stat_colored`, `stat_trend`, `empty_state`, and `empty_state_action` previously returned `Response::none()` unconditionally — the signature was misleading (`if ui.badge("New").hovered { … }` compiled but never fired and `.on_hover(...)` tooltips could not attach). They now carry real `hovered` / `gained_focus` / `lost_focus` / `right_clicked` state for the widget's hit-test rect. The single-line widgets (`badge`, `badge_colored`, `key_hint`) reserve the slot via `Context::interaction()` before their text (matching the spinner / gauge / separator pattern); the column widgets (`stat*`, `empty_state`) return the `Response` the container layout already produces instead of discarding it. `empty_state_action` keeps `clicked` / `changed` tied to its action button while surfacing hover / right-click for the whole placeholder. **Migration:** statement-form callers (`ui.badge("New");`) compile unchanged; any caller asserting `response.hovered == false` now sees real state.
- **`refactor(widgets)`! — `ScrollState::progress_ratio() -> f64`; `progress() -> f32` deprecated** (#243) — `ScrollState::progress() -> f32` was the only `f32` ratio left after the v0.20 `f32 → f64` ratio unification (Gauge / LineGauge / SplitPaneState / `progress` / `progress_bar` / `animate_value` / GaugeResponse / SplitPaneResponse). `progress_ratio() -> f64` is now the canonical accessor and `progress() -> f32` is `#[deprecated(since = "0.21.0")]`, delegating to it. `gauge` / `progress_bar` already take `f64`, so call sites can drop any `as f64` cast. **Migration:** `scroll.progress()` → `scroll.progress_ratio()` (no in-repo callers existed). See Deprecated.
- **`refactor(context)`! — `use_state_named` hook family naming unified** (#240) — The `_named` family now follows the "no-suffix = init closure" convention so it matches `use_state(init)` and `use_state_keyed(id, init)` (per `docs/NAMING.md` "find an analogous method, match its shape"). `Context::use_state_named(id, init)` now takes an init closure (previously required `T: Default`); the `T: Default` shorthand moved to the new `Context::use_state_named_default(id)`, mirroring `use_state_keyed_default`. `use_state_keyed` / `use_state_keyed_default` already matched and are unchanged. **Migration:** `use_state_named::<T>("id")` → `use_state_named_default::<T>("id")`; `use_state_named_with("id", init)` → `use_state_named("id", init)`. See Deprecated.
- **`docs`! — reconcile `API_DESIGN.md` / `NAMING.md` with shipped surface; `code_block` becomes a consuming builder, `code_block_*` deprecated** (#271) — Resolves five doc-vs-code drifts so the canonical design docs compile against the actual crate: `alert` arg order corrected to the shipped `(message, level)`; Rule 1 rewritten to the shipped consuming-builder shape (`mut self -> Self`, Drop-render, `.show()`); `progress` doc corrected to the shipped `-> Response`; the `_colored` contradiction resolved by **blessing** the suffix as the canonical color-override variant (the immediate widgets that return `Response` have no chainable builder to host `.color()`), with `NAMING.md` gaining `_hd` / `_halfblock` / `_styled`. Code: a new `CodeBlock<'a>` consuming-builder (Drop-render, mirrors `Gauge`) — `ui.code_block(code).lang(l).numbered().show()` — so `code_block` now returns `CodeBlock<'_>` (renders on Drop, bare-statement callers unaffected), and the three `code_block_*` variants are `#[deprecated(since = "0.21.0")]` behavior-preserving aliases. `CodeBlock` is re-exported alongside `Gauge` / `Breadcrumb`. **Migration:** statement-form `ui.code_block(code);` compiles unchanged; `code_block_numbered` / `code_block_lang` / etc. → the `CodeBlock` builder. See Deprecated and Docs.

### Added

- **`feat(layout)` — `ContainerBuilder::wrap()` flex-wrap + `ContainerBuilder::basis(u32)` flex-basis** (#258) — SLT's analogue of ink/Yoga `flexWrap="wrap"` + `flexBasis`. `wrap()` makes a `row()` flow children that overflow the available width onto subsequent lines (multi-line row), stacking lines on the cross axis — the immediate-mode primitive for tag clouds, chip lists, wrapping toolbars, and responsive card grids that reflow on resize without per-frame breakpoint math. Within-line spacing uses `gap`/`col_gap`; between-line spacing uses `row_gap` (else `gap`). A child wider than the full width occupies its own line (clipped, as a single-line row clips), and a wrapping row reports the correct multi-line `min_height` so a parent `col()` reserves enough rows. `wrap()` is row-only (a documented no-op on `col()`). `basis(u32)` sets the flex-basis — the initial main-axis size that `grow` grows from and `shrink` (#161) shrinks from — defaulting to the child's min-width (current behavior) when unset. Both are opt-in and non-breaking. Threaded via new `Command::WrapMarker(i32)` (carrying the cross-axis gap) / `Command::BasisMarker(u32)` scalar markers (mirroring `ShrinkMarker` #161), so the `Command` enum stays `<= 128` bytes and `WidthSpec` / `HeightSpec` / `Constraints` are untouched (their 24-byte guard holds). `layout_row` now extracts a shared `layout_row_line` per-line body; the wrap pass partitions children greedily and lays each line out with it. Preserves the signed `gap_overlap` gap math (#222). `_ASSERT_LAYOUT_NODE_SIZE` bumped 320 → 328 for the two new 4-byte scalar fields (`cross_gap: i32`, `flex_basis_raw: u32`).
- **`feat(layout)` — `ContainerBuilder::gap_overlap(u32)` signed inter-child gap** (#222) — SLT's analogue of ratatui `Layout::spacing(-1)`. `gap_overlap(1)` makes adjacent children overlap by one cell on the main axis so two adjacent bordered panels collapse their duplicate border edge into a shared column (row layout) or row (column layout). The internal gap pipeline (`LayoutNode::gap`, `ContainerConfig::gap`, `BeginContainerArgs` / `BeginScrollableArgs::gap`, `ContainerBuilder::gap`) is now `i32`; `layout_row` / `layout_column` / `justify_offsets` and the intrinsic-size kernels use `i64` intermediates with `saturating_add_signed`, so an overlap larger than a child's extent saturates at 0 — no panic, no wrap. The public `gap(u32)` / `row_gap` / `col_gap` / `ContainerStyle` APIs are unchanged (source-compatible); only `gap_overlap` can store a negative value. Rendering of the shared cell is last-write-wins (no automatic `┼` junction merge yet — tracked as a follow-up), so overlapping panels should use compatible border styles. `_ASSERT_LAYOUT_NODE_SIZE` is unaffected (`i32` is the same 4 bytes as `u32`).
- **`feat(context)` — in-frame async `ctx.spawn` / `ctx.poll` API (feature `async`)** (#234) — `Context::spawn<T>(future) -> TaskHandle<T>` launches a future onto the ambient Tokio runtime from inside the frame closure; `Context::poll(&handle)` retrieves the result on a later frame (`Some` exactly once, then `None`). Closes the ergonomics gap versus `run_async`'s external mpsc channel for the common "click → spawn fetch → show result next frame" flow (bubbletea `tea.Cmd` inspiration). Dropping a `TaskHandle` cancels the in-flight task (`JoinHandle::abort`), drained every frame via `AsyncTasks::maintain()` in the frame-kernel round-trip so cancellation fires even on a frame that calls neither `spawn` nor `poll`. The registry round-trips through `Context` exactly like the scheduler table.
- **`feat(context)` — zero-dep frame-clock scheduler** (#248) — A wall-clock, async-free scheduler built on the existing per-frame state round-trip (mirroring `named_states`). New `Context` methods: `schedule(id, dur) -> bool` (one-shot, fires once at/after the deadline), `every(id, dur) -> u32` (recurring, returns whole intervals since last frame, never dropping or double-counting across stalled frames), `debounce(id, dur, dirty) -> bool` (typeahead primitive; fires once after a quiet window, re-armed on every dirty frame), `exclusive(group, id) -> bool` (most-recent claim wins, superseded ids stay cancelled — Textual `@work(exclusive=True)` semantics), `cancel(id)`, and `elapsed(id) -> Option<Duration>`. Deadlines use a single `std::time::Instant` sampled at frame start (`frame_instant`), not `diagnostics.tick`, because `run_frame_kernel` never advances the tick. The `SchedulerState` timer table is moved into `Context` at frame start and back at frame end, where untouched slots are GC'd so abandoned timers cannot leak. Works under `--no-default-features` and without the `async` feature; no new dependencies. Complements #234 (which owns off-thread work); this only defers work to a future frame on the existing loop.
- **`feat(theme)` — external TOML theme files + serde hot-reload watcher** (#267) — A file-backed theming pipeline behind the existing `serde` feature plus a new optional `theme-watch` feature for live hot-reload. `Color::from_hex` / `to_hex` and a custom symmetric serde impl serialize/deserialize colors as human-friendly tokens (`"#rrggbb"` / `"#rgb"`, named, `"indexed:N"`) that round-trip through TOML. `WidgetTheme` gains serde derives; `WidgetTheme` / `WidgetColors` / `Theme` get struct-level `serde(default)` so partial documents fill from defaults. New `ThemeFile { theme, widgets }`, `ThemeLoadError`, and convenience `Theme::from_toml_str` / `Theme::load` in `src/style/theme_io.rs`. `ThemeWatcher` (feature `theme-watch`, via `notify`) offers a non-blocking `poll()` that returns the latest parsed theme on change and keeps the last good theme on a parse error (no panic, logs to stderr). New `examples/theme_hot_reload.rs`. Optional deps `toml` (under `serde`) and `notify` (under `theme-watch`) stay out of the default and WASM builds. Purely additive; no existing fields, signatures, or derives changed.
- **`feat(style)` — BLINK / OVERLINE modifiers, underline color/style, theme-aware syntax palette** (#266) — Closes three text-styling gaps versus ratatui / bubbletea / ink. (1) `Modifiers` gains `BLINK` (`1<<6`) and `OVERLINE` (`1<<7`) using the two spare `u8` bits, with `Style::blink()` / `overline()` builders; `apply_style_delta` / `apply_style` emit `SlowBlink` / `NoBlink` and `OverLined` / `NotOverLined`. (2) `Style` gains `underline_color: Option<Color>` and `underline_style: UnderlineStyle` (`Straight` / `Double` / `Curly` / `Dotted` / `Dashed`, default `Straight`); both builders imply the `UNDERLINE` bit and emit the raw escapes crossterm cannot express — `CSI 4:Nm` for non-straight styles and `SGR 58` / `SGR 59` for underline color. (3) `Theme` gains `syntax: SyntaxPalette` (9 token-category colors); every preset supplies a palette and `ThemeBuilder` gets a `syntax()` setter, so `highlight_name_to_style` now resolves every colorful token through `theme.syntax.*` with no hardcoded One Dark RGB literals remaining (`dark()` / `one_dark()` output preserved byte-for-byte). `HIDDEN` is deferred (the `Modifiers` `u8` has exactly two free bits, both consumed here; adding it requires widening to `u16`, a later breaking change). `Cell` still fits the 64B cache-line budget. New `SyntaxPalette` / `UnderlineStyle` re-exported from the crate root. Non-breaking: `Style` / `Theme` extended with defaulted fields, `Modifiers` adds constants only.
- **`feat(buffer)` — RTL/bidi text reordering to visual order via UAX #9** (#260) — Every string passed to `Buffer::set_string` / `set_string_linked` was stored in logical order and painted left-to-right by column, so RTL scripts (Hebrew, Arabic, Farsi, Syriac, Thaana) rendered mirrored and mixed LTR+RTL runs were scrambled — terminals in cell-addressed mode do not apply the Unicode Bidirectional Algorithm themselves. A new `bidi` module helper is added at the single chokepoint `set_string_inner`: `needs_bidi_reorder` is a cheap conservative character-class pre-scan that lets pure-LTR input skip the reorder entirely (no allocation, no `unicode-bidi` call — byte-identical to before), and `reorder_line_visual` runs UAX #9 only on lines that actually contain RTL / explicit-bidi codepoints. Existing width, clip, zero-width-attachment, wide-char trailing-blank, control-char sanitization, and OSC 8 hyperlink logic are unchanged and apply to the reordered glyph stream. Gated behind a new default-on `bidi` Cargo feature (`unicode-bidi` 0.3, optional); under `--no-default-features` the fast path is the only path (identical to v0.20.1). Render-only: input state stays logical; caret/selection mapping and Arabic shaping are out of scope.
- **`feat(event)` — opt-in Kitty `REPORT_ALL_KEYS` + `KeyCode::Modifier` variant** (#261) — SLT could not deliver modifier-only key events (a bare Ctrl / Shift / Alt / Super press or release): the Kitty flags pushed omitted `REPORT_ALL_KEYS_AS_ESCAPE_CODES`, so a spec-compliant terminal never emitted them, and `from_crossterm` had no `KeyCode::Modifier` variant to receive them. Adds a public `ModifierKey` enum mirroring crossterm's `ModifierKeyCode` with SLT naming, a `KeyCode::Modifier(ModifierKey)` variant, and a `from_crossterm` arm mapping all 14 variants. A new opt-in `RunConfig.report_all_keys` bool (default `false`, no effect without `kitty_keyboard`) is threaded through `Terminal` / `InlineTerminal::new` → `TerminalSessionGuard` → `write_session_enter` via a pure `kitty_flags` helper. `EventBuilder` gains `key_modifier()` for headless tests.
- **`feat(keymap)` — cross-frame `key_chord` sequence matching; `key_seq` deprecated** (#262) — `key_seq` was advertised as multi-key sequence detection (vi `gg`, leader keys) but only matched when every key arrived in one poll batch, making chords unreachable at human typing speed. A persistent per-context `ChordState` buffer now round-trips through `FrameState` (same `std::mem::take` out/in pattern as `keyed_states`); the new `key_chord` / `key_chord_timeout` buffer partial input across frames, fire exactly once on completion, consume the completing key so downstream widgets do not double-handle it, reset on a mismatching key (longest-suffix overlap, vi semantics), and expire stale prefixes via the tick clock used by notifications/animation (default `DEFAULT_CHORD_TIMEOUT_TICKS = 60`, ~1s at 60Hz). Leader notation (`<space>` / `<leader>` tokens, or a literal space) is supported; modifier chords remain out of scope. `key_seq` is kept as a `#[deprecated(since = "0.21.0")]` thin wrapper delegating to `key_chord`, so existing callers compile and silently gain correct cross-frame behavior. See Deprecated.
- **`feat(widgets)` — interactive color picker widget** (#257) — Adds a palette / swatch-grid + hex-entry color picker over the existing `Color` model, closing the completeness gap for theming, settings, and design-tool UIs (there was no runtime way to choose a `Color`). `ColorPickerState` + `PickerMode` ship with `new(colors)`, `tailwind()` (22 c500 shades), `columns()`, and a `selected()` accessor that prefers a parsed `#RRGGBB` / `#RGB` hex value. `Context::color_picker` / `color_picker_colored`: arrow keys / hjkl move a clamped 2D cursor (no wrap), Tab toggles palette / hex, hex keystrokes route to an embedded `TextInputState` with validation, Enter / Space confirm, and left-clicks hit-test swatch cells (all handled keys / clicks consumed). Swatches emit a full-RGB background and a `contrast_fg` marker; the terminal flush layer downsamples per `ColorDepth`, and each `Rgb` swatch carries a `#RRGGBB` label so the picker stays legible under `NoColor`. New `WidgetTheme.color_picker` slot + const builder; `ColorPickerState` / `PickerMode` re-exported from the crate root; new `color_picker` example.
- **`feat(widgets)` — standalone `PaginatorState` + `paginator()` widget** (#256) — Pagination math and key/click navigation were welded onto `TableState`, so there was no composable way to page over arbitrary item counts (wizards, slide decks, carousels). Adds a standalone `PaginatorState` owning a page index over a generic item count, plus a `paginator()` / `paginator_colored()` interactive widget with `Dots` (default) and `Arabic` styles (`PaginatorStyle`). Follows the `tabs()` pattern: register focus, consume Left / h / PageUp (prev) and Right / l / PageDown (next), click a dot to jump, click counter halves to step. Dots auto-fall back to Arabic past 12 pages to avoid overflow. `Response.changed` iff the page moved; no-op-safe when `total_items == 0`. `TableState` is left untouched (sharing the page math is deferred). Re-exported from `lib.rs`.
- **`feat(widgets-input)` — `number_input` stepper widget** (#255) — Adds a stateful numeric stepper field as a sibling to the bar-style slider. `NumberInputState` holds value / min / max / step plus an integer-mode flag, an in-progress edit buffer, and a `parse_error`. `Context::number_input` renders a `▾ value ▴` field that adjusts via Up/k (+step) and Down/j (−step) clamped to `[min, max]`, via the scroll wheel over the field rect (`prev_hit_map` pattern), and via direct typing (digits, one `.` in float mode, leading `-` when `min < 0`) — committing on Enter, discarding on Esc, editing on Backspace. Invalid input sets `parse_error` and leaves the committed value untouched; integer mode rounds to whole numbers, float mode formats via `format_compact_number`. Consumes all handled key/scroll events and themes via `theme.primary` / `text_dim` / `error`. `NumberInputState` re-exported from `lib.rs` and the `context.rs` widgets facade.
- **`feat(widgets-interactive)` — variable-height `virtual_list` (per-item height)** (#253) — Adds a row-accurate variant of `virtual_list` so chat / feed bubbles of differing heights virtualize correctly while preserving the existing fixed-height fast path byte-for-byte. `ListState` gains an optional per-item height model: caller-provided `item_heights` (clamped to `>= 1`) plus a lazily-rebuilt prefix sum (`row_prefix`) gated behind a dirty flag, and a `viewport_row_offset` that tracks the cumulative top-row offset while `viewport_offset` keeps its "top item index" meaning. New `with_item_heights` / `set_item_heights` / `clear_item_heights`. `Context::virtual_list_variable` computes the visible item range so the rendered items sum to at most `visible_height` rows; PageUp / PageDown advance by the item count that fills a viewport of rows, not a fixed item count. An item taller than the viewport renders from its top and is never skipped. Rendering stays O(visible): prefix-sum lookups are O(log n) via binary search, rebuild is O(n) behind the dirty flag. With no per-item heights set, output is identical to the existing `virtual_list` (both delegate to a shared `virtual_list_impl`). Purely additive, not breaking.
- **`feat(widgets-interactive)` — table per-column renderer, column constraints, multi-row selection** (#251) — Extends `TableState` and `Context::table` with three structural capabilities while keeping the existing string-grid API byte-identical for all-`Auto`, single-select callers. (1) A `TableColumn` width enum (`Auto` / `Fixed` / `Min` / `Max` / `Percent`) settable per column via `TableState::column_widths_spec`; `resolve_column_widths` overlays the spec onto the content-derived widths each frame (`Percent` against the live area width), clamping/truncating cells with an ellipsis to fit `Fixed` / `Max`. (2) Multi-row selection: a `multi_selected` HashSet + `selection_anchor` with `toggle_row` / `select_range` / `select_single` / `clear_selection` helpers and `prune_selection` wired into `rebuild_view` so stale view indices never leak on `set_rows` / `set_filter` / sort. Space toggles the focused row, Ctrl+Space toggles without clearing, Shift+Up/Down extends a contiguous range; plain click replaces with one row, Shift+click ranges from the anchor, Ctrl+click toggles. (3) `Context::table_with(state, |row, col, raw| -> (String, Style))`: a per-frame per-column renderer (no stored closure, so `TableState` keeps deriving `Clone`). `Response.changed` now also fires on multi-selection changes; selected members render with a dimmed background distinct from the brighter cursor row. `TableColumn` re-exported from `lib.rs`.
- **`feat(widgets-input)` — per-field form validators with triggers, built-ins, aggregate errors** (#252) — Moves form validation from a positional, fn-pointer slice to per-field, state-capturing closures co-located with each field. Adds a `Validator` newtype wrapping `Box<dyn Fn(&str) -> Result<(), String>>` (so validators can close over state — impossible with the old `fn` pointer), a `ValidateTrigger` (`OnChange` / `OnBlur` / `Manual`, default `OnBlur`), and a chainable `FormField::validate()` builder with `.on_change()` / `.on_blur()` / `.manual()` and `run_validators()`. `Context::form_field` now runs a field's validators automatically per its trigger (blur is derived from a focus edge tracked on the field via `observe_focus`, so the `text_input` public API is unchanged). A `validators` built-in module ships `required`, `min_len`, `max_len`, `email`, `range_i64`, `range_f64`, `one_of`, and a handwritten glob-style `regex` (no regex / email crate dependency). `FormState` gains `is_valid()`, `errors()`, `validate_all()`, and `validate_with()` (cross-field rules); the positional `validate(&[..])` is retained as a `#[deprecated(since = "0.21.0")]` shim. Async validation behind the `async` feature: `validate_async` spawns on the Tokio runtime and `form_field` polls a oneshot each frame. `Validator` / `ValidateTrigger` / `validators` / `AsyncValidation` (async-gated) re-exported from the crate root. See Deprecated.
- **`feat(calendar)` — range-select mode + optional time-of-day** (#254) — Extends `CalendarState` with an opt-in range mode (anchor + extent stored as absolute `CalDate`s so a range can span month/year boundaries) and an optional hour/minute row; single-date mode stays the default and renders byte-for-byte unchanged. New public types `CalDate` / `CalendarSelect`; new methods `with_range`, `with_time`, `mode`, `selected_range`, `selected_time` (all additive). Keyboard: Shift+Left/Right/Up/Down and Shift+H/L extend the range from the anchor by the same ±1/±7 day deltas; Enter/Space sets the anchor, Shift+Enter/Space sets the extent (plain h/l and `[`/`]` month bindings from v0.20 preserved). Mouse: plain left-click anchors, Shift+left-click sets the extent (new `EventBuilder::click_with` carries modifiers). Render: the interior range band uses `theme.surface`, endpoints use `selected_bg/fg`, cursor highlight retained; the time row renders `HH:MM` only when enabled. `Response.changed` is the OR of selection/range/time deltas.
- **`feat(widgets-interactive)` — type-to-filter on the `select` dropdown** (#250) — An open `select` with more than a handful of options was impractical with cursor-only navigation. Typing now filters the option list (fuzzy subsequence match, reusing `CommandPaletteState::fuzzy_score`), arrow keys navigate the filtered subset, Backspace edits the query, and Esc clears a non-empty query before closing; Enter selects the cursor's filtered item. `SelectState` gains a public `filter` field (callers can pre-fill or inspect the live query) and a `filtered_indices()` helper. The cursor now indexes the filtered subset; printable keys (including `j` / `k` / space) type into the filter, so arrow keys are the sole navigation while open. An empty query preserves the prior rendering byte-for-byte.
- **`feat(terminal)` — runtime capability probe + automatic blitter ladder** (#264) — SLT now negotiates with the terminal at session enter instead of guessing from `TERM` / `TERM_PROGRAM` allowlists. A one-shot DA1 (`CSI c`) / DA2 (`CSI > c`) / XTGETTCAP + Kitty-graphics probe (≤150ms, reusing the existing OSC round-trip infra, cached in a `OnceLock`) fills a read-only `Capabilities` snapshot (`truecolor`, `sixel`, `kitty_graphics`, `kitty_keyboard`, `sync_output`, and a `BlitterSupport { half, quad, sextant }` set), exposed via `Context::capabilities() -> &Capabilities` and re-exported from the crate root alongside `Blitter` / `BlitterSupport`. DA1 attribute `4` confirms sixel; XTGETTCAP `Tc` (or `COLORTERM`) confirms truecolor; Kitty graphics is confirmed via the APC `_G i=31` ack. Image rendering routes through `Capabilities::best_blitter()` — an automatic ladder (Kitty graphics > Sixel > sextant > half-block) where the first supported rung wins and **app code never selects a protocol**. `sixel_image()` now consults the probed `sixel` flag first, falling back to the env allowlist only when the probe is silent. Companion fix: WezTerm and Ghostty are added to the `terminal_supports_sixel()` env-fallback allowlist (via `TERM_PROGRAM`) so both render images instead of `[sixel unsupported]`. On a headless backend (`TestBackend` / piped stdout) the probe is skipped and every field defaults conservatively. Non-breaking: all additive; `SLT_FORCE_SIXEL` still forces sixel. Out of scope (tracked separately): a real sextant renderer (the ladder slot falls through to half-block) and animated image protocols.
- **`feat(terminal)` — iTerm2 OSC 1337 inline-image blitter + sprixel damage matrix** (#265) — Adds the fourth image path alongside Kitty / Sixel / half-block: `Context::iterm_image(data, cols, rows)` and `Context::iterm_image_fit(data, cols)` emit a spec-correct OSC 1337 `File=inline=1;size=..;width=..;height=..;preserveAspectRatio=..:<base64>\x07` sequence. Unlike Kitty/Sixel (raw RGBA), the iTerm2 path takes **encoded image-file bytes** (PNG/JPEG/GIF) and lets the terminal decode and scale — the only pixel-accurate path on Tabby, older iTerm2 builds, and WezTerm's iTerm2-compat mode. Detection integrates into the #264 capability ladder: a new `Capabilities.iterm2` flag is filled by env identity (`TERM_PROGRAM` in {iTerm.app, WezTerm, Tabby, mintty}, or `SLT_FORCE_ITERM=1`) and `Blitter::Iterm2` slots between Sixel and Sextant. On an unsupported terminal both methods reserve the `cols`×`rows` box and draw `[iterm2 unsupported]`, mirroring the Sixel fallback; `#[cfg(not(feature = "crossterm"))]` stubs keep `--no-default-features` builds compiling. Second: a **sprixel damage matrix** (notcurses-style `SprixelCell::{Opaque, Mixed, Transparent, Annihilated}` per owned cell) replaces the all-or-nothing `flush_raw_sequences` guard for the non-Kitty paths. Sixel now routes through `Buffer::sprixel_place` (same observable output, fewer re-blits); a pixel graphic is re-emitted **only** when its `(x, y, content_hash)` changed or a text write annihilates a covered cell — a text edit in a transparent/uncovered region of a Sixel now emits **zero** passthrough bytes. Kitty keeps its existing `KittyImageManager` lifecycle unchanged. Non-breaking and purely additive; `iterm_image*` are new, `sixel_image` / `kitty_image*` / `image` signatures and behavior are unchanged.
- **`feat(widgets-display)` — `scrollbar()` click-to-jump + thumb drag** (#249) — Fills in the behavior behind #241's `&mut ScrollState -> Response` signature: the bar is now a real input surface, mirroring `split_pane`'s drag handle. A left mouse-down inside the track but outside the thumb jumps `state.offset` so the clicked row maps proportionally to the content (top cell → offset 0, bottom cell → `max_offset`); a mouse-down on the thumb sets `ScrollState::dragging`, and subsequent drags scroll proportionally to the cursor's y within the track even when the cursor leaves the track on the x-axis, until mouse-up clears `dragging`. The handler hit-tests the previous-frame track rect from `prev_hit_map` and consumes only the mouse events it acts on, so wheel scrolling over a sibling `scrollable()` keeps working and is never double-counted; offset moves clamp via the existing `scroll_down` max-offset math, and a moving frame reports `Response.changed = true`. Modal suppression matches `mouse_down`; with no overflow the bar renders nothing, consumes nothing, and leaves drag state untouched. `ScrollState` gains a `pub dragging: bool` field (default `false`) and a `pub fn set_offset(&mut self, offset: usize)` clamping setter — both additive and non-breaking. Vertical-only; horizontal click-jump and page-on-track-click stay out of scope.
- **`feat(lib)` — devtools inspector (focused-widget style panel + focus chain)** (#268) — Extends the F12 layout debugger (#201) with an in-process devtools inspector toggled independently via Ctrl+F12. When active and a widget has focus, a resolved-style panel shows the focused widget's index, name, layout rect, fg/bg color, padding, and constraints; a focus-chain panel lists every focusable in order with a `>` cursor on the current focus and the registered name for any named entry. When nothing is focusable a single notice line is drawn. This reuses the already-built layout tree (one focused-node DFS) and the focus snapshot threaded in from `FrameState` — no new per-frame traversal or collection. New `inspector()` / `set_inspector()` public API; `DiagnosticsState.inspector_mode` defaults to `false` so existing apps render identically. Not breaking. F12, Shift+F12, `set_debug`, and the status-bar format are untouched.
- **`feat(context)` — opt-in scoped cached region `ContainerBuilder::cached(version_key, f)`** (#273) — An *author-controlled* stability gate for the LLM token-streaming workload, where "append one token, re-render the whole frame" re-walks the entire pipeline (closure → `build_tree` → `compute` → `collect_all` → `render`) every token even for large static chrome (#171's row-hash only short-circuits the downstream flush stage). `cached(key, f)` lets the author declare a subtree stable via a `u64` key they already own (e.g. a hash of the non-streaming inputs); when the key is unchanged from the previous frame at that call site it is classified as a *cache hit*, otherwise a *miss* (key change / new call site / first frame / resize). **This is not reactive binding** (permanently rejected, `docs/COMPETITIVE_ANALYSIS.md` P2-4 / `docs/DESIGN_PRINCIPLES.md` R2): `f` runs **every frame** exactly like `.col(f)`, so output is **byte-for-byte identical** to an uncached container in all cases and there is zero behavior change when unused. The current implementation lands the *safe, reversible* half — a measured, author-keyed gate plus hit/miss diagnostics (`Context::region_cache_hits()` / `region_cache_misses()`) — and **deliberately does not** skip `f` on a hit, because eliding the body would require splicing recorded commands and replaying focus / hit-map / scroll / raw-draw feedback, which risks reintroducing the retained tree R2 forbids (out of scope; tracked as a follow-up). New `StreamingTextState::version()` / `StreamingMarkdownState::version()` (monotonic, bumped on `push` / `start` / `clear`) expose the stream delta so callers key the *surrounding chrome* off it ("cache the chrome, not the stream"). Phase-0 streaming baseline added as `bench_streaming_append_chat` (`benches/benchmarks.rs`). Per-call-site keys round-trip through `FrameState::region_versions` (same alloc-reuse + recycle discipline as `commands_buf`) and are invalidated on resize. Non-breaking; all additive. `Command` enum and `LayoutNode` size guards untouched (no new variants/fields).
- **`feat(test-utils)` — `PtyBackend` + `PtyFrame` end-to-end escape-byte harness** (#274) — Behind the dev-only `pty-test` feature (off by default), `PtyBackend` drives the *real* `Terminal` flush pipeline into an in-process `Vec<u8>` sink, so the actual escape/image-protocol bytes that ship to a terminal — SGR runs, OSC 8 hyperlinks, Sixel (`\x1bPq`), Kitty graphics (`\x1b_Ga=`), and color-depth-downsampled SGR — are asserted as whole frames. A private `Sink` indirection in `Terminal` lets `Terminal::with_sink` target the in-process buffer; the production `Terminal::new` / `run()` path is byte-identical. Assertions: `assert_emits`, `assert_not_emits`, `last_raw`, `frames_raw`, `with_color_depth`. End-to-end byte assertions in `tests/pty_ansi.rs` cover a styled-text SGR run, a Sixel envelope, a Kitty APC, an OSC 8 hyperlink, and truecolor-vs-256 SGR divergence (the styled-Red case pins crossterm's real `38;5;1` emission, not legacy `31`). This is the byte/protocol regression tier the buffer-only `TestBackend` and plain-text `insta` snapshots deliberately cannot reach. No real TTY required — the in-process `Vec<u8>` sink reproduces on `ubuntu-latest`. See CI.

### Fixed

- **`fix(layout)` — honor embedded `\n` in `wrap_lines` / `wrap_segments`** (#246) — `text(...).wrap()` collapsed pre-formatted multiline strings into a single line: `\n` has display width 0 and was glued into the current word token, so it never triggered a break. This broke every path that renders text carrying hard line breaks — LLM / streaming output, file contents, and error / stack-trace dumps (exactly SLT's AI-native target). Hard breaks are now resolved before soft wrapping: split on `\n` (CRLF normalized) into paragraphs, then word-wrap each independently. `wrap_lines` uses `split('\n')` (not `str::lines()`) so a trailing `\n` yields a trailing empty line; `wrap_segments` factors its kernel into `wrap_segments_paragraph` and keeps a no-newline fast path, so output is byte-identical for the common no-break case. A `\n` / `\r` never reaches a cell.
- **`fix(layout)` — `scroll_row()` honored direction; horizontal scrolling added** (#247) — `Context::scroll_row` advertised horizontal scrolling but silently built a `Direction::Column` scrollable: `finish()` discarded the caller's `.row()` / `.col()` direction, so the scroll engine only ever translated and clipped on the y-axis. The fix threads the caller's direction and an x-offset through the pipeline (`BeginScrollableArgs` gains `direction` + `scroll_offset_x`; `LayoutNode` gains `scroll_offset_x` + `content_width`; `BeginScrollable` honors `direction` instead of hardcoding `Column`) and adds a full x-axis mirror of the vertical scroll path: a `Direction::Row` flexbox arm that measures natural width and lays out into an over-wide virtual area on overflow, x-clipping in `visible_area`, a `set_string_clipped_x` writer that trims leading off-screen columns, x-translation of borders / scroll children, and left/right scroll indicators. `collect_all` shifts every collected rect by `x_offset` exactly as it does `y_offset`. `ScrollState` gains `offset_x` / `content_width` / `viewport_width` plus `scroll_left` / `scroll_right` / `can_scroll_left` / `can_scroll_right` / `progress_x` / `set_bounds_x`; `auto_scroll_nested` handles horizontal wheel + shift+wheel. Not breaking: all new types are `pub(crate)`; `ScrollState` and `scroll_row` signatures are unchanged. (`_ASSERT_LAYOUT_NODE_SIZE` 328 → 336 for two scalar `u32`s.)
- **`fix(layout)` — grapheme-cluster segmentation for wrap / truncate / cursor** (#259) — SLT segmented text by Unicode scalar everywhere a string is wrapped, truncated, or a cursor moves, so a user-perceived character spanning multiple scalars (ZWJ flag 🇰🇷, family emoji 👨‍👩‍👧‍👦, Devanagari क्षि, Thai กำ) was sliced mid-cluster on a wrap / truncate boundary or under `split_long_word`, and textarea / text_input cursors stepped into the middle of a cluster. Every segmentation site now routes through extended grapheme clusters (`unicode-segmentation` `graphemes(true)`), measuring width on the whole cluster via `UnicodeWidthStr`. The recent paragraph-split-on-`\n` behavior (#246) is preserved — iteration is now per-cluster *within* each paragraph; the no-newline fast path is unchanged. `truncate_with_ellipsis` stops on cluster boundaries (an overflowing cluster is dropped whole); new `grapheme_count` / `byte_index_for_grapheme` / `cluster_width` helpers; textarea / text_input Left/Right/Home/End/Backspace/Delete and column counts step by cluster. Adds `unicode-segmentation = "1"` as an unconditional core dep (no_std-friendly / WASM-safe). ASCII / Latin-1 behavior is byte-identical (cluster index == scalar index for ASCII).
- **`fix(terminal)` — handle SIGTSTP / SIGCONT job-control suspend/resume** (#263) — On Unix, Ctrl+Z (SIGTSTP) stops the process in kernel space before any `Drop` glue or panic hook can run, leaving the terminal in raw mode on the alternate screen with the cursor hidden, with no re-entry on SIGCONT (`fg`) — so the terminal stayed broken until exit / `reset`. A signal-hook background thread is now installed per run loop (all four modes: `run_with`, `run_inline_with`, `run_static_with`, `run_async_loop`) that, on SIGTSTP, runs the full session teardown (disable raw mode, leave alt screen for fullscreen, show cursor, disable bracketed paste / focus / mouse / kitty) then re-raises the default-disposition SIGTSTP to genuinely stop; on SIGCONT it re-enters the same session from a `RunConfig` snapshot and flags `NEEDS_FULL_REDRAW`, consumed at the top of each loop iteration to force a clear + repaint. New `RunConfig::handle_suspend` (default `true`, opt-out builder; `#[non_exhaustive]` keeps it backward-compatible). Unix-only, gated `#[cfg(all(feature = "crossterm", unix))]` — a no-op on Windows / WASM / non-crossterm. Uses only signal-hook's safe API, preserving `#![forbid(unsafe_code)]`; `signal-hook` is a unix-gated optional dep pulled by the `crossterm` feature (already vendored transitively, so no new lock entries).

### Perf

- **`perf(flush)` — eliminate per-frame allocations in the hot flush loop** (#269) — Hoists the run-coalescing scratch and swaps the per-frame heap allocations in the flush path for reused / borrowed state. None was catastrophic alone, but they compound on style-dense full redraws and image-heavy Kitty frames — the two workloads where SLT most wants to beat ratatui / bubbletea / ink. Output is byte-identical; both fast paths (per-row hash skip #171, Kitty placement diff #206) are preserved. `run_buf` is hoisted to a reused `String` field on `Terminal` + `InlineTerminal` (cleared-not-dropped each frame, capacity persists) and threaded `&mut` into `flush_buffer_diff`; OSC 8 hyperlink opens emit via three borrowed `Print()`s instead of a throwaway `format!`ed `String`; the Kitty flush replaces its two per-frame `HashSet`s with reused `SmallVec` dedup scratch (linear `contains` + sorted `binary_search`, faster at the 0–8 image counts this path sees, no SipHash); `compress_rgba` returns `Cow<[u8]>` so the no-compression path borrows the RGBA slice instead of cloning; and per-row hashing swaps `DefaultHasher` (SipHash) for a hand-rolled, dependency-free FNV-1a (row/image equality is not a security boundary, so the crypto-strength hash is needless per-frame tax — a deliberate deviation from the issue's `ahash` suggestion to avoid a new dependency and trip no `cargo deny` / `audit` gate).
- **`perf(docs)` — committed criterion baselines + ratatui head-to-head; wide and animation benches** (#270) — Replaces the unmeasured `TODO: measure` target table in `docs/PERFORMANCE.md` with real `cargo bench` medians and backs the speed claims with committed numbers. `benches/benchmarks.rs` gains a `full_render_dims` group (80×24, 120×40, 300×100 sharing one `render_dashboard` body), an `animation/churn_200x60` bench (content / progress / sparkline change every iter, forcing a non-empty diff each frame), `headtohead_200x60/{slt,ratatui}` rendering the same dashboard into each framework's in-memory backend (no real I/O), and `flush/full_redraw_300x100` + `flush/sparse_change_300x100`. `docs/PERFORMANCE.md` adds a "Measured baselines" table (Apple M3 Pro, macOS 26.4, rustc 1.95.0) and a "Head-to-head vs ratatui" subsection, and fixes stale pipeline line refs. `ratatui = "0.29"` is added to `[dev-dependencies]` only — it never enters the published `superlighttui` dependency tree. No runtime / library code changes (measurement + docs honesty only).

### Deprecated

- **`deprecated(context)` — `Context::use_state_named_with`** (#240) — Now a `#[deprecated(since = "0.21.0")]` alias for the renamed `use_state_named(id, init)`. Same behavior (delegates directly), continues to compile with a deprecation warning until the planned v1.0 removal. Switch call sites to `use_state_named(id, init)`.
- **`deprecated(context)` — `Context::use_memo_ref`** (#272) — New `#[deprecated(since = "0.21.0")]` method preserving the original `&T`-returning `use_memo` behaviour (byte-equivalent body, `(D, T)` slot) for callers that cannot adopt the `Memo<T>` handle yet. Scheduled for removal in a later minor (v0.22.0+). Migrate to `ui.use_memo(&d, f).copied(ui)` / `.get(ui)`.
- **`deprecated(widgets)` — `ScrollState::progress`** (#243) — `progress() -> f32` is `#[deprecated(since = "0.21.0")]`, delegating to `progress_ratio() -> f64`. Migrate to `progress_ratio()` to drop any `as f64` cast at gauge / progress-bar call sites.
- **`deprecated(keymap)` — `Context::key_seq`** (#262) — Now a `#[deprecated(since = "0.21.0")]` thin wrapper delegating to `key_chord`. Existing callers compile and silently gain correct cross-frame sequence behavior; migrate to `key_chord` / `key_chord_timeout`.
- **`deprecated(widgets-display)` — `code_block_numbered` / `code_block_lang` / `code_block_numbered_lang`** (#271) — The three `code_block_*` variants are `#[deprecated(since = "0.21.0")]` behavior-preserving aliases now that `code_block` returns a `CodeBlock<'_>` consuming-builder. Migrate to `ui.code_block(code).lang(l).numbered().show()`.
- **`deprecated(widgets-input)` — `FormState::validate(&[..])`** (#252) — The positional, fn-pointer `validate(&[..])` is retained as a `#[deprecated(since = "0.21.0")]` shim with identical behavior. Migrate to per-field `FormField::validate()` builders plus `FormState::validate_all()` / `validate_with()`.

### CI

- **`ci(gallery)` — VHS gallery gate + tape coverage parity** (#274) — A new `gallery` job renders every `.tape` in the repo through VHS and asserts each produces its declared `Output` asset at a non-trivial byte size, uploading the generated assets as a workflow artifact (no auto-commit); `*.tape` is now tracked. A `.tape` exists for every gallery asset advertised in `README.md` (recreated `demo_fire` / `demo_spreadsheet`, added `demo`, `demo_dashboard`, `demo_website`, `demo_game`, `demo_pretext`), and `tests/gallery_manifest.rs` (plain `cargo test`, no VHS) fails if README ↔ tape parity drifts. The `pty-test` feature is exercised in the gate (clippy + `cargo test` default and `--features pty-test`, plus `cargo hack --each-feature` with `pty-test` isolated). Replaces the manual "tmux verification for visual demos before release" release-checklist line in `AGENTS.md`.

### Docs

- **`docs` — reconcile `API_DESIGN.md` / `NAMING.md` with the shipped surface** (#271) — Five doc-vs-code drifts resolved so the canonical design docs compile against the actual crate: `alert` arg order corrected to `(message, level)`; Rule 1 rewritten to the shipped consuming-builder shape (`mut self -> Self`, Drop-render, `.show()`) with the PR checklist updated to match; the `progress` doc corrected to the shipped `-> Response`; the `_colored` contradiction resolved in one direction by **blessing** the suffix as the canonical color-override variant (the `API_DESIGN.md` checklist now permits `_colored` and cross-refs `NAMING.md`); and the `NAMING.md` suffix table extended with `_hd` / `_halfblock` / `_styled` plus a v0.21.0 Deprecations section for the `code_block_*` aliases. The accompanying `code_block` builder + deprecations are listed under Changed (Breaking) and Deprecated.

## [0.20.1] - 2026-04-29

## [0.20.1] - 2026-04-29

### Deprecated

- **`deprecated(layout)` — `Context::col_gap` and `Context::row_gap`** — The two-arg shorthand collides with `ContainerBuilder::col_gap` / `ContainerBuilder::row_gap`, which set the *row-finalize* / *column-finalize* main-axis gap (Tailwind `gap-x` / `gap-y` axis convention) and so mean the opposite thing despite the same name. Use `ui.container().gap(n).col(f)` / `.row(f)` instead — same output, no name collision. AI-generated code that hits the old form continues to compile with a deprecation warning until the planned v0.21+ removal.

### Docs

- **`docs(skills)` — `.claude/skills/slt/{SKILL,REFERENCES}.md` and `.claude/skills/slt-migration/SKILL.md` synced to v0.20** — Mental-model section trimmed, 5 API rules and 5 Layer model formalized, v0.20 removed-API table inlined (`gauge_w`, `gauge_colored`, `line_gauge_with`, `breadcrumb_sep`, `LineGaugeOpts`, `HighlightRange::single`, `label_owned`), Korean trigger phrases added, hook-ordering decision table for `use_state` / `use_state_named` / `use_state_keyed`, per-domain reference-example index. Migration skill version banner bumped from v0.19.2 → v0.20.0.
- **`docs(skills)` — Rule 6 (return-type pattern) added to `SKILL.md`** — `Context` methods return `&mut Self` for chainable display mutators (`text`, `link`, `styled`, style chain) or `Response` for interaction results (every stateful interactive widget plus `col` / `row` / `modal`); `line` / `line_wrap` / `screen` continue an inline-text chain so they return `&mut Self`. The split is the most common AI-generated compile error — chaining `.bold()` on `ui.button(...)` etc. — and now has a single discoverable rule.
- **`docs(skills)` — Custom widget pattern decision guide** — Function form (`fn render_card(ui, &data)`) covers the 90% case; `impl Widget` is for caller-owned state types and third-party crates exporting widgets through trait-bound APIs. Closes the "when do I pick which" gap that previously left readers to guess from the trait example alone.
- **`docs(rustdoc)` — `# Example` blocks added to the status family** — `badge`, `badge_colored`, `key_hint`, `stat`, `stat_colored`, `stat_trend`, `empty_state`, `empty_state_action` (`src/context/widgets_display/status.rs`) each carry a runnable `no_run` example. Closes the patch-safe doc-only audit gap flagged in v0.20.0.
- **`docs(rustdoc)` — `# Example` block added to `vsplit_pane`** — `src/context/widgets_display/split.rs:66` — paired with the existing `split_pane` example so both orientations are equally discoverable.
- **`docs(readme)` — Removed version-specific "v0.20 Demo Catalog"** — The 20-row table of `v020_*` demos with issue numbers belongs in `docs/EXAMPLES.md` (already linked from the same page) rather than the top-level README, which should stay timeless across minor releases. Replaced with a tighter "Demo Launcher" subsection pointing readers at the per-release catalog. Same applies to the inline `# All v0.20 demos at once` comment in the launcher snippet — generalized to "full feature-tour spread".

### Refactor

- **`refactor(examples)` / `refactor(tests)` — 25 demo and integration files migrated off `Context::col_gap` / `Context::row_gap`** to the explicit `ui.container().gap(n).col(f)` / `.row(f)` form. 22 example files (counter, demo, demo_design_system, cookbook_*, system_tour, v020_tour, v020_use_state_keyed, v020_modal_trap, v020_theme_subtree, v020_spacing_scale, anim, etc.) and 3 integration tests (`v020_interaction_regression`, `v020_theme_modal_demos`, `v020_widthspec_demo`). Output is byte-identical (same finalize path, same gap value) — the change is purely about removing the deprecated form so AI training data and downstream copy-paste land on the unambiguous shape from the start.

### Fixed

- **`fix(tests)` — `tests/v020_perf_alloc.rs` cross-test allocator contamination** — Every `#[test]` in the file now grabs the file-wide `measure_lock` mutex via the new `enter_perf_test()` helper on its first line. The pre-fix `measure_allocs` lock protected only the measurement critical section, so non-measuring sibling tests still ran concurrently and their `String::from(...)` / `Vec::new()` calls leaked into the global `ALLOC_COUNT`. Pattern manifested as flaky `framestate_reuse_steady_state` / `kitty_placement_flush` / `use_state_keyed_*` budget breaches whose noise scaled with macOS thread-cache timing. Root cause now fixed in source — the `--test-threads=1` workaround in `.github/workflows/ci.yml` (line 41-46) was removed in the same change.
- **`fix(buffer)` — `dead_code` warning under `--no-default-features`** — `Buffer::recompute_line_hashes`, `Buffer::row_clean`, `Buffer::row_hash` (`src/buffer.rs:475-540`) are gated on `#[cfg(any(feature = "crossterm", test))]`. The methods exist solely to support the per-row hash fast-path inside `flush_buffer_diff` (added in #171), which is itself behind the `crossterm` feature. Without the gate they showed as `dead_code` whenever the crate was built with `--no-default-features`, tripping `cargo check -p superlighttui --no-default-features` on a clean tree. No public-API change — methods stay `pub(crate)`.

### CI

- **`ci(test)` — Removed `--test-threads=1` from the Test job** — `.github/workflows/ci.yml` now runs `cargo test --all-features` with the default parallel runner. Justified by the `tests/v020_perf_alloc.rs` source fix above; CI run time drops by ~10 s on the typical SLT testsuite size.

## [0.20.0] - 2026-04-28

### Added

- **`feat(test-utils)` — `TestBackend::record_frames()` + `FrameRecord` history** (#229) — Opt-in frame recorder. Every `render()` call appends a `FrameRecord { snapshot, lines }` accessible via `tb.frames()`. `FrameRecord` exposes `assert_contains`, `to_string_trimmed`, and per-row text. Disabled by default → zero allocation overhead for tests that don't need history.
- **`feat(test-utils)` — `TestBackend::sequence()` builder + `type_string` helper** (#230) — Multi-step interaction sequences without manual `focus_index` / `prev_focus_count` threading. Methods: `.tick()`, `.key(KeyCode)`, `.type_string(&str)`, `.events(Vec<Event>)`, `.run()`. Backend-level `tb.type_string("hi", render)` fires one frame per character.
- **`feat(buffer)` — `Buffer::snapshot_format()`** (#231) — Stable styled-snapshot string for `insta::assert_snapshot!` compatibility. Named palette colors → short codes (`red`, `light_blue`); RGB → `#rrggbb`; indexed → `idx<N>`; canonical modifier order (`bold,dim,italic,underline,reversed,strikethrough`). Format guaranteed stable across patch and minor versions; locked by `tests/snapshot_format_stability.rs`.
- **`feat(test-utils)` — `assert_not_contains` / `assert_line_not_contains` / `assert_empty_line` / `assert_style_at`** (#232) — Negative assertion helpers on `TestBackend`. Failures show offending row indices and full row contents; `assert_style_at` reports `(x, y, expected, actual)` on style mismatch.
- **`feat(context)` — `Response::right_clicked` / `gained_focus` / `lost_focus`** (#208) — three new public bool fields on every widget `Response`. `right_clicked` mirrors the existing `clicked` logic for `MouseButton::Right`. `gained_focus` is `true` exactly on the frame focus moves to the widget; `lost_focus` is `true` exactly on the frame focus moves away. Mutually exclusive within a single Response. Hooked into `begin_widget_interaction` so all widgets that use the standard interaction path (button / table / select / radio / checkbox / toggle / tree etc.) populate the signals automatically.
- **`feat(hooks)` — `Context::use_state_keyed` / `use_state_keyed_default`** (#215) — runtime-string-keyed persistent state. Accepts `impl Into<String>`, so `format!("item-{i}")` works in dynamic loops where `use_state_named` (which requires `&'static str`) does not. Stored in a parallel `keyed_states: HashMap<String, Box<dyn Any>>` on `Context` / `FrameState`. Mirrors the namespace-collision + per-frame-allocation caveats of `use_state_named`. **See breaking section below for the `State<T>` Copy removal.**
- **`feat(hooks)` — `Context::use_effect`** (#216) — dependency-tracked side effects. `ui.use_effect(|deps| do_thing(deps), &deps)` runs the closure on the first frame and on every frame thereafter where `*deps != stored_deps`. Positional hook (same rules as `use_state` / `use_memo`). Fire-and-forget — no cleanup callback. Doc warns that `use_effect` inside `error_boundary` may re-fire on rollback.
- **`feat(focus)` — `register_focusable_named` + `focus_by_name` + `focused_name`** (#217) — Ink-style named focus manager. `register_focusable_named(name)` is a drop-in replacement for `register_focusable()` that records `name → focus_index`. `focus_by_name(name)` requests focus on the named widget; resolution happens against the previous frame's map (deferred-command pattern). `focused_name()` returns the name of the currently focused widget, if any. Compatible with the existing positional Tab/Shift+Tab cycling.
- **`feat(context)` — `Context::key_presses_when` + `Context::consume_event`** (#218) — public focus-gated key-press iterator and per-event consume helper. `key_presses_when(active)` returns an empty iterator when `active=false` and the same items as the internal `available_key_presses` when `active=true`. `consume_event(idx)` is the public counterpart of the crate-internal `consume_indices`, enabling user-land `Widget` impls to mark events handled. Out-of-range indices silently no-op.
- **`feat(context)` — `Response::on_hover` / `on_hover_ui` chaining** (#209) — Attach a tooltip (or run an arbitrary tooltip-rendering closure) directly on a widget's `Response` without the order-sensitive `ui.tooltip(...)` post-call. Composes cleanly: `if ui.button("Save").on_hover(ui, "Saves the file").clicked { ... }`. Skips alloc when `hovered == false` or `text` is empty.
- **`feat(anim)` — `Context::animate_bool` / `animate_value` shorthand** (#210) — Zero-boilerplate implicit animation keyed by `&'static str`, stored in `named_states`. `animate_bool(id, value) -> f64` returns 0.0..=1.0 over `DEFAULT_ANIMATE_TICKS` (12 ticks ≈ 200 ms @ 60 Hz). `animate_value(id, target, duration) -> f64` retargets smoothly from the current interpolated value; `duration_ticks == 0` snaps. First call snaps to target with no visible pop.
- **`feat(container)` — `ContainerBuilder::fill()` shorthand** (#220) — Self-documenting alias for `.grow(1)` (CSS `flex: 1`, ratatui `Constraint::Fill(1)`). One-liner that improves readability of the most common flex case without changing semantics.
- **`feat(rect)` — `Rect::center_in` / `center_horizontally_in` / `center_vertically_in`** (#221) — Position a sized rect centered inside a parent (the inverse of `Rect::centered`). Matches ratatui v0.30. Clamps to parent extent on oversize. `const fn` — usable in static contexts.
- **`feat(modal)` — `ModalOptions` + `Context::modal_with`** (#225) — opt-in WCAG 2.1 SC 2.4.3 (Focus Order) compliance. `ModalOptions { tab_trap: true }` prevents focus escape when programmatic `set_focus_index` or a stray click lands focus outside the modal range. `ModalOptions::default()` enables `tab_trap`. Plain `Context::modal(...)` keeps the legacy non-trapping behavior unchanged for backward compatibility — i.e. `ui.modal(f)` and `ui.modal_with(ModalOptions::default(), f)` deliberately produce different focus semantics. Use `modal_with(ModalOptions::default(), f)` (or `ModalOptions { tab_trap: true, ..Default::default() }`) when you want the WCAG-aligned trap; keep `modal(f)` for the v0.19 escape-friendly behavior.
- **`feat(theme)` — `ContainerBuilder::theme(theme)`** (#226) — per-subtree theme override. Swaps `ctx.theme` (and `dark_mode` flag) for the duration of the closure body, restoring on exit — including on panic. Nested `.theme(...)` calls compose correctly: outer theme resumes once the inner scope closes. Independent of `provide` / `use_context` (general-purpose context injection); this method directly mutates the active theme so every built-in widget (which reads `self.theme`) picks up the change without opt-in.
- **`feat(theme)` — `Theme::compact()` / `Theme::comfortable()` / `Theme::spacious()` density presets** (#227) — base spacings 1 / 2 / 3 respectively. Matches the existing `Spacing` scale (`xs` / `sm` / `md` / `lg` / `xl` / `xxl`). `compact()` is bit-identical to existing presets, preserving v0.19 visuals when adopted explicitly.
- **`feat(theme)` — `Theme::with_spacing(spacing)`** (#227) — mutate spacing on any preset (Nord, Dracula, custom) without touching colors.
- **`feat(widgets-display)` — `split_pane` / `vsplit_pane`** (#223) — resizable horizontal/vertical split containers driven by `SplitPaneState`. Drag the 1-cell handle (`│` / `─`) with the mouse, or focus it (Tab) and use arrow keys to grow/shrink the first pane by 5% per press. `SplitPaneResponse` exposes `ratio` and `drag_active`.
- **`feat(widgets-display)` — `gauge` (chainable builder)** (#224, builder finalized in v0.20.0 API consistency pass) — block-fill progress bar with optional centered inline label (e.g. `█████████ 60% ░░░░░░`). Chainable: `ui.gauge(ratio).label(s).width(n).color(c)`. Color-tiered by default (`success` < 50%, `warning` 50–80%, `error` ≥ 80%); `.color(c)` disables tiering. Auto-renders on `Drop`; call `.show()` for a `GaugeResponse` (derefs to `Response`). `ratio` is `f64` for parity with `animate_value`, chart APIs, and `progress_bar`.
- **`feat(widgets-display)` — `line_gauge` (chainable builder)** (#224, builder finalized in v0.20.0 API consistency pass) — single-line gauge with configurable fill/empty characters and an optional trailing label. Chainable: `ui.line_gauge(ratio).label(s).width(n).filled(c).empty(c)`. Auto-renders on `Drop`; call `.show()` for a `GaugeResponse`.
- **`feat(widgets-display)` — `scrollable_with_gutter` + `GutterOpts<G>`** (#235, signature finalized in v0.20.0 API consistency pass) — scrollable container variant rendering a per-line left gutter (line numbers, breakpoint markers, etc.) plus search-result highlight bands. The bookkeeping arguments collapse into `GutterOpts<G>`; use `GutterOpts::line_numbers(total, viewport)` for the 90% case or `GutterOpts::new(total, viewport, |i| ...)` for custom labels. Companion API on `ScrollState`: `set_highlights`, `highlight_next`, `highlight_previous`, `clear_highlights`, `current_highlight`. `HighlightRange` is re-exported at the crate root; use `HighlightRange::line(i)` for single-line and `HighlightRange::span(start, count)` for multi-line ranges. Returns `GutterResponse` carrying the current highlight index and total count.
- **`feat(lib)` — `Context::static_log(line)`** (#233) — append-only scrollback widget API. Inside the frame closure, queue lines that get committed to the terminal's history above the inline dynamic area. Drains automatically through `slt::run_static` / `slt::run_static_with`; no-op (with a `cfg(debug_assertions)` warning) on full-screen and inline runtimes that have no scrollback channel. Inspired by Ink's `<Static>`. Companion accessor `Context::take_static_log()` exposes the same buffer to custom backends and `TestBackend` callers.
- **`feat(keymap)` — `WidgetKeyHelp` trait + `Context::publish_keymap` / `published_keymaps` / `keymap_help_overlay`** (#236) — opt-in trait for widgets to publish their `&'static [(key, description)]` shortcut list. The framework aggregates every keymap registered this frame (cleared at frame start by `run_frame_kernel`) and `keymap_help_overlay(open)` renders an automatic modal listing all bindings — wire it to `?` / `F1` for instant discoverability. Standalone `PublishedKeymap` struct exposed for downstream widgets / palettes.
- **`feat(lib)` — `RunConfig::handle_ctrl_c(bool)`** (#238) — opt-out for the auto-Ctrl+C-quits behavior. Defaults to `true` (preserves v0.19 contract). Setting `false` delivers Ctrl+C to the frame closure as a normal `Event::Key` with `KeyModifiers::CONTROL` — matches RataTUI's raw-mode semantics so users migrating code that already handles Ctrl+C explicitly do not need to fork SLT. Threaded through `run_with`, `run_inline_with`, `run_static_with`, and `run_async_loop`. `run()` rustdoc updated to note that wrapping with `crossterm::terminal::enable_raw_mode()` / `disable_raw_mode()` is redundant — SLT enters raw mode automatically.

### Changed

- **`change(theme)` Built-in widgets now derive padding/gap from `theme.spacing`** (#227) — code_block, code_block_numbered, accordion, tooltip, help, help_colored, tabs, checkbox, toggle, select trigger, calendar header, text_input, suggestion box, command palette, markdown code blocks. Default theme spacing is unchanged (`Spacing::new(1)`), so every preset produces v0.19-identical output by default. To get larger paddings, use `Theme::comfortable()`/`Theme::spacious()` or set `theme.spacing` explicitly via `ThemeBuilder::spacing(...)`.
- **`change(examples)` Cargo example list compacted from 53 → 16** — `Cargo.toml` sets `autoexamples = false` and lists 16 explicit `[[example]]` entries: 6 tour binaries (`v020_tour`, `cookbook_tour`, `showcase_tour`, `canvas_tour`, `text_tour`, `system_tour`), 5 standalone demos (`hello`, `counter`, `demo`, plus 2 perf tools), 3 dev tools, and 2 v0.20 reports. Source files for the demos that compose into tours stay in `examples/` and are reached via `#[path = ...] mod` includes from the tour binaries — see `docs/DEMO_GUIDE.md` for the archetype rules.

### Fixed

- **`fix(focus)` — `register_focusable_named` now allocates a slot eagerly and reserves it for the next `register_focusable()` call** (#217 follow-up) — In v0.20.0-preview the call queued a name and waited for a following widget to drain it, which made `register_focusable_named("x")` a silent no-op when called standalone (the `name → slot` map never picked up the binding). The new behaviour allocates the slot on the named call itself and stores the slot id as a one-shot reservation: the very next `register_focusable()` reuses it instead of allocating a fresh slot, so widgets like `text_input`, `button`, and `tabs` placed immediately after still inherit the name. Both shapes work — "name + widget" (the common idiom) and "name alone" (custom focusable regions, unit tests). Verified by 24 tests in `tests/v020_hooks_focus.rs`.
- **`fix(chart)` — Legend names and treemap labels are clipped with an ellipsis (`…`) instead of bare-truncated** — `crate::chart::truncate_label(text, max_cols)` is the new shared helper. Returns the original text when it fits, an ellipsis-suffixed prefix when it does not, and an empty string when `max_cols < 3` (drops the label entirely rather than emit a 1- or 2-cell garbled prefix). Used by `chart::render` for legend names (after the legend column budget is computed against y-axis width and a `MIN_PLOT_COLS = 4` reservation) and by `treemap` for cell labels. Pre-fix output showed `Memor` / `TypeS`; post-fix shows `Memo…` / `Type…` or drops the label.
- **`fix(examples)` — Tab clicks in `cargo run --example demo` now persist** — `examples/demo.rs` lifted all per-frame `let mut state = ...` into a `pub struct DemoState` owned by `main()`. Previously every render re-created `TabsState`, `TextInputState`, etc., which made tab clicks visibly flash for ≈ 0.1 s before snapping back to the first tab. The same `pub fn render(ui, &mut state)` + `pub fn render_snapshot(ui)` split applied to `v020_keymap_help`, `v020_gutter_highlights`, `v020_ctrl_c_passthrough`, and `v020_dx_shortcuts` so they keep state across frames when embedded in `v020_tour` (per `docs/DEMO_GUIDE.md` §2).
- **`fix(widgets-interactive)` — `virtual_list` keeps cursor mid-viewport instead of always anchored to the bottom** (#192) — Added `pub(crate) viewport_offset: usize` to `ListState` (`Default = 0`, additive). The `virtual_list` viewport now sticks to the cursor on entry/exit only, mirroring every other TUI library. Pre-fix moving up dragged the entire viewport because `start = selected - vh + 1`. Test: `virtual_list_cursor_not_anchored_to_viewport_bottom`.
- **`fix(widgets-interactive)` — `calendar` `h`/`l` now move ±1 day; `[` / `]` move ±1 month** (#193) — Vim convention restored. Pre-fix `h`/`l` were aliased to `prev_month` / `next_month`, which contradicted the universal vim "single-cell move" mental model. `Left`/`Right` arrows still move ±1 day too. Calendar rustdoc carries a keybinding table; `WidgetKeyHelp` updated so the `?` overlay reflects the new bindings. Test: `calendar_h_l_move_by_day`.
- **`refactor(widgets-input)` — `FilePickerState::selected_file()` disambiguates from `selected: usize`** (#98) — Added `pub fn selected_file(&self) -> Option<&PathBuf>`; the existing `selected()` method is `#[deprecated(since = "0.20.0")]` and delegates to `selected_file()`. The duplicate identifier (`pub selected: usize` field vs `pub fn selected() -> Option<&PathBuf>` method) was confusing readers. Migration: replace `state.selected()` with `state.selected_file()` to clear the deprecation warning.
- **`feat(widgets-input)` — Textarea undo/redo (`Ctrl+Z` / `Ctrl+Y`)** (#102) — Pure additive. `TextareaState` now holds a `history: Vec<TextareaSnapshot>` (default cap 100, configurable via `history_max(cap)` builder) plus `history_index: usize`. Snapshots are pushed before destructive mutations (insert, Enter, Backspace, Delete, paste). Rapid character typing coalesces into a single undoable batch (one snapshot per "edit burst" rather than one per keystroke). 5 new tests in `tests/textarea_undo.rs`. Programmatic `set_value()` clears history (replacement is not undoable).
- **`refactor(container)` — `ContainerBuilder::scroll_offset` hidden from rustdoc** (#149) — Added `#[doc(hidden)]` (Option B from the issue) so the implementation-detail builder method stops appearing in the public docs. `cargo-semver-checks` still tracks the symbol so promote to `pub(crate)` happens at v1.0. No behavior change.
- **`feat(widgets-display)` — `scrollbar()` returns `Response`** (#184) — Reserves a future-compatible extension point for click-to-jump and drag handling without another breaking change. `Response::none()` for now. All in-crate call sites continue to compile (statement form, response ignored).
- **`perf(layout)` — drain `commands` Vec in `build_tree` to reuse capacity across frames** (#150) — `build_tree(commands: Vec<Command>)` → `build_tree(&mut Vec<Command>)` using `drain(..)`. `run_frame_kernel` reclaims via `mem::take`. Steady-state allocation count for the per-frame command buffer drops -15% (1300 → 1100 over 100 frames in serial mode).
- **`perf(layout)` — reuse `line_segs` scratch in `wrap_segments`** (#157) — Hoisted the per-line `Vec<Segment>` out of the outer loop; `mem::replace` returns an empty buffer with the previous capacity. Output byte-identical (existing `wrap_segments_*` tests + alloc-count budget hold). Internal-only, no public API change.
- **`feat(flexbox)` — Opt-in proportional `.shrink()` flag for overflow handling** (#161) — `ContainerBuilder::shrink(self) -> Self` marks a child eligible for CSS-style proportional shrink when `fixed_width > available`. Default behaviour (no shrink, overflow-by-design) is preserved. Implementation uses a `Command::ShrinkMarker` indirection (mirrors `FocusMarker` / `InteractionMarker`) so `Constraints` size invariant (`_ASSERT_CONSTRAINTS_SIZE == 24`) is preserved. 3 new layout tests cover (a) default-off, (b) all-shrink, (c) mixed.
- **`perf(terminal)` — Per-row hash skip in `flush_buffer_diff`** (#171) — Added `Buffer::line_hashes` + `line_dirty` (`pub(crate)`); rows with unchanged hash skip cell iteration. Bench `bench_flush_static_200x60`: **113–138 µs → 127 ns (~1000× speedup)** on fully-static screens. Sparse and full-redraw paths unchanged. Uses `std::collections::hash_map::DefaultHasher` — no new dep.
- **`feat(layout)` — `DebugLayer` enum for F12 overlay opt-in** (#201) — Added `Shift+F12` keybinding that cycles `All → TopMost → BaseOnly → All`. Plain `F12` still toggles the overlay on/off. Per-variant rustdoc + `# Example` blocks on `DebugLayer`, `Context::debug_layer`, `Context::set_debug_layer`. The enum + getter/setter base shipped earlier in v0.20; this adds the missing keybinding and rustdoc.

### Closed (verified already applied in v0.19.3)

The following v0.19.x-milestoned issues had their fix land in PR #202 (v0.19.3 `0a56880`) ahead of this release. The fix is part of v0.20.0 transitively; no separate v0.20 commit was needed.

- **#134** `screen_hook_map` cache-hit `String` alloc removed (verified at `src/context/widgets_display/layout.rs:226-232`).
- **#146** `filled_circle` integer Newton's-method `isqrt`. (`u64::isqrt` would be cleaner but is gated behind MSRV 1.84+; SLT MSRV is 1.81. Tracked as a `TODO(msrv)` for v0.21+.)
- **#147** Breakpoint variants for `min_h` / `max_h`.
- **#148** `#[deprecated]` aliases for `pad` / `min_width` / `max_width` / `min_height` / `max_height` (canonical short forms `p` / `min_w` / `max_w` / `min_h` / `max_h`).
- **#152** `LayoutNode::group_name` widened to `Option<Arc<str>>` (collect-time pointer-bump, not heap alloc).
- **#153** `LayoutNode` text-only fields hoisted into `Box<TextNodeData>` — measured `size_of::<LayoutNode>()` 432 → 304 bytes (-29.6 %). `_ASSERT_LAYOUT_NODE_SIZE` const-asserts the upper bound.
- **#155** `FrameData` re-use via `&mut` parameter (`collect_all(node, data)` + `mem::take` reclaim in `lib::run_frame_kernel`).
- **#162** Viewport bound check before bottom-border corner render in `render_container_border`.

### Known v0.21 migration notes

A design-discipline audit of v0.20.0 surfaced four critical drifts that require a *breaking* change to fully resolve. They are intentionally deferred to v0.21.0 so v0.20.0 stays a single-bump migration:

1. **Hook family naming asymmetry** — `use_state_named` (no init closure, requires `Default`) vs `use_state_named_with` (init closure) flips the suffix relative to `use_state_keyed` (init closure) vs `use_state_keyed_default` (no init, requires `Default`). v0.21 will pick the "no-suffix = init closure" convention (matches `use_state(init)`) and add `#[deprecated]` aliases.
2. **`scrollbar()` and `separator()` return shape** — `scrollbar` already returns `Response::none()` in v0.20 (#184); `separator` / `separator_colored` still return `&mut Self` from a legacy text-chain pattern that doesn't carry chainable methods worth chaining. v0.21 promotes them to `Response` so the `M4 — no () returns` rule from `docs/ARCHITECTURE.md` is met everywhere.
3. **`status` family fake `Response::none()` returns** — `badge` / `key_hint` / `stat` / `stat_colored` / `stat_trend` / `empty_state` return `Response::none()` for shape compatibility but never populate interaction fields. v0.21 will route them through `self.interaction()` so `.on_hover` / `.hovered` / `.gained_focus` work.
4. **`ScrollState::progress() -> f32`** — outlier in the v0.20 ratio surface (every other ratio is `f64`: gauge, line_gauge, split_pane, animate_value, progress_bar). v0.21 adds `progress_ratio() -> f64` and `#[deprecated]`s the `f32` form.

The audit also identified several *patch-safe* doc-only gaps (missing `# Example` / `# Panics` sections on hook methods, status family widgets, `vsplit_pane`) that will land as a follow-up in `0.20.x` rather than block this release.

### Performance

- **`perf(context)` reuse 6 per-frame `Vec`/`HashSet` allocations via `FrameState`** (#204) — `context_stack`, `deferred_draws`, `rollback.group_stack`, `rollback.text_color_stack`, `pending_tooltips`, `hovered_groups` now follow the `mem::take` pattern established by #150 / #155. Steady-state allocation count for a 100-frame loop drops from a baseline that scaled with these six fields to a tight per-frame budget (verified by `tests/v020_perf_alloc.rs::framestate_reuse_steady_state_alloc_count_low`).
- **`perf(layout)` pre-size `wrap_segments` per-style-run `String` with `with_capacity`** (#205) — eliminates the realloc on the first character pushed at every style boundary in `wrap_segments`. Capacity is computed from the remaining bytes in the source segment, capped at `max_width * 4` to bound over-allocation. Output is byte-identical to the prior implementation (`tests/v020_perf_demo.rs::wrap_segments_with_capacity_preserves_byte_output`).
- **`perf(terminal)` avoid `Vec<KittyPlacement>` clone in `InlineTerminal::flush`** (#206) — `KittyImageManager::flush` now accepts a `row_offset: u32` and applies it arithmetically at point of use. The `prev_placements` diff stores post-offset y values so resize-driven offset changes still re-emit. Eliminates one `Vec` allocation + N `Arc::clone`/`Arc::drop` round-trips per inline-mode frame with images (`tests/v020_perf_alloc.rs::kitty_placement_flush_alloc_count_low` confirms 1 alloc across 100 stable flushes).
- **`perf(render)` modal-aware `dim_buffer_around` replaces full-buffer scan** (#228) — for the common modal-with-margin case, `render` now calls `dim_buffer_around(modal_rect)` which walks only the four strips outside the modal instead of the full O(W×H) buffer. The legacy `dim_entire_buffer` path is retained for the zero-size-modal fallback. Visible output is unchanged (`tests/v020_perf_demo.rs::modal_dim_path_preserves_modal_content`).

### Breaking

- **API consistency pass on new widgets** — `gauge` / `line_gauge` / `breadcrumb` and `scrollable_with_gutter` were unified onto a single design language so v0.20 does not ship five new widgets with five argument styles. The five mismatched signatures became three Egui-style chainable builders + one options struct. The new builders are the only public form; no deprecated shim wrappers ship in v0.20. v0.19 preview users who manually constructed the unstable `gauge_w` / `gauge_colored` / `line_gauge_with(LineGaugeOpts)` / `breadcrumb_sep` signatures should migrate to the builders:

  ```rust
  // before (v0.19.x preview)
  ui.gauge(0.42, "CPU");                                       // 2 positional
  ui.gauge_w(0.42, "CPU", 48);                                 // 3 positional
  ui.gauge_colored(0.42, "CPU", 48, Color::Red);               // 4 positional
  ui.line_gauge(0.42, LineGaugeOpts::default().width(48).label("CPU"));
  ui.breadcrumb_sep(&["Home", "src"], " > ");
  ui.scrollable_with_gutter(
      &mut scroll, total, viewport, |i| line_label(i), |ui, i| { ... }
  );

  // after (v0.20.0)
  ui.gauge(0.42).label("CPU");
  ui.gauge(0.42).label("CPU").width(48);
  ui.gauge(0.42).label("CPU").width(48).color(Color::Red);
  ui.line_gauge(0.42).label("CPU").width(48);
  ui.breadcrumb(&["Home", "src"]).separator(" > ");
  ui.scrollable_with_gutter(
      &mut scroll,
      GutterOpts::line_numbers(total, viewport),    // 90% case shortcut
      |ui, i| { ... },
  );
  ```

  The new builders auto-render on `Drop` so a bare `ui.gauge(0.5).label("CPU");` is the idiomatic form when the response isn't needed; call `.show()` to capture a `GaugeResponse` / `BreadcrumbResponse`.

- **`f32 → f64` unification on ratio APIs (`gauge` / `line_gauge` / `split_pane`)** — every public `f32` ratio in v0.20 is widened to `f64` to align with `Context::animate_value` (`f64`), chart APIs (`f64`), and `progress_bar` (`f64`). Touched APIs: `Context::gauge` / `line_gauge` argument, `GaugeResponse.ratio`, `SplitPaneState::{ratio, min_ratio, new, with_min_ratio, set_ratio}`, `SplitPaneResponse.ratio`, `DEFAULT_SPLIT_MIN_RATIO`. Most callers need no change because Rust auto-coerces float literals (`SplitPaneState::new(0.5)` works either way). Explicit `f32` casts (`ratio as f32`) at the call site must be removed; use `f64` arithmetic throughout, or cast `as f64` once at the boundary. The `f32` ratio inside `style/color.rs` blending math is intentional graphics-internal precision per `docs/API_DESIGN.md` Rule 2 exception.

- **`refactor(widgets-display)` — `scrollable_with_gutter` now takes `GutterOpts<G>`** (#235 follow-up) — the four-positional signature `(state, total_lines, viewport_height, gutter_fn, body_fn)` was hard to read and easy to misorder. v0.20 collapses the bookkeeping arguments into a `GutterOpts<G>` struct: `pub fn scrollable_with_gutter(&mut self, state, opts: GutterOpts<G>, body_fn)`. The 90% case (1-based line numbers) gets a `GutterOpts::line_numbers(total, viewport)` shortcut so most callers never write the labeling closure. Use `GutterOpts::new(total, viewport, gutter_fn)` for custom labels (breakpoints, Git diff markers, fold indicators, etc.).

- **`refactor(style)` — `Constraints` redesign with `WidthSpec`/`HeightSpec`** (#237 — closes #207, #219). The `Constraints` struct now holds two enum-typed fields, `width: WidthSpec` and `height: HeightSpec`, instead of the v0.19 trio of `Option<u32>` / `Option<u8>` fields per axis. Builder methods (`min_w`, `max_w`, `min_h`, `max_h`, `w`, `h`, `w_pct`, `h_pct`) are preserved as ergonomic shortcuts that set the appropriate variant. New: `w_ratio(num, den)` / `h_ratio(num, den)` for exact integer-fraction sizing — `Ratio(1, 3)` produces `area / 3` (floor division; for `area = 80, num = 1, den = 3` → `26`). `size_of::<Constraints>()` drops from 36 → 24 bytes (33 % reduction); `WidthSpec` and `HeightSpec` are 12 bytes each. The `MinMax` variant uses sentinel encoding (`min = 0` means "no minimum", `max = u32::MAX` means "no maximum") so the variant fits in 12 bytes.

  Migration:

  ```rust
  // before (v0.19)
  Constraints {
      min_width: Some(10),
      max_width: Some(40),
      ..Default::default()
  }
  // after (v0.20)
  Constraints::default().w_minmax(10, 40)
  // or piecewise:
  Constraints::default().min_w(10).max_w(40)
  ```

  Direct field reads (`c.min_width`, `c.max_width`, `c.width_pct`, …) become accessor calls (`c.min_width()`, `c.max_width()`, `c.width_pct()`, …) — they still return `Option<u32>` / `Option<u8>` so the receiving code typically only needs to add parentheses. For imperative mutation (rare; previously `c.min_width = Some(v)`), use the new setter methods (`set_min_width`, `set_max_width`, `set_width_pct`, …).

  `serde` wire format changes: persisted `Constraints` JSON from v0.19 will not deserialize into v0.20 because the field shape is different. Re-export persisted data after upgrading.
- **`State<T>` is no longer `Copy`** (#215) — required to support the `Keyed(String)` variant of the internal `StateKey` enum. `Clone` is still derived (cheap for `Indexed` / `Named`, allocates one `String` for `Keyed`). **Migration**: if you previously relied on implicit copy semantics — for example `let s = ui.use_state(...); use_a(s); use_b(s);` — call `s.clone()` explicitly: `use_a(s.clone()); use_b(s);`. An audit of every `State<T>` use site in `src/`, `tests/`, `examples/` showed **zero** sites depended on `Copy`; existing call sites borrow or move the handle and continue to compile unchanged.
- **`break(theme)` Spacing scale activation may shift visuals** (#227) — if you customized themes with non-default spacing (e.g., `Spacing::new(2)`), affected widgets now respect that scale. Migration: set `Theme::spacing` explicitly via `ThemeBuilder::spacing(...)` or use `Theme::with_spacing(...)` to lock down the visual you depend on. The 10 stock presets still ship `Spacing::new(1)`, so upgraders who never touched the spacing field see no change.
- **`refactor(widgets-display)` — `breadcrumb` is now a chainable builder (#213, builder finalized in v0.20.0 API consistency pass)** — replaced the four-variant API (`breadcrumb`, `breadcrumb_with`, `breadcrumb_response`, `breadcrumb_response_with`) with a chainable builder. `ui.breadcrumb(segments)` returns a `Breadcrumb<'_>` that auto-renders on `Drop`; chain `.separator(s)` or `.color(c)` and call `.show()` to capture a `BreadcrumbResponse` (derefs to `Response`, so `.hovered`, `.rect`, `.focused` work on `r`).

  Migration:
  ```rust
  // before (v0.19):
  let clicked = ui.breadcrumb(&segments);            // Option<usize>
  let (resp, clicked) = ui.breadcrumb_response(&segments);
  let clicked = ui.breadcrumb_with(&segments, " > ");

  // after (v0.20):
  ui.breadcrumb(&segments);                                 // simple
  let r = ui.breadcrumb(&segments).show();                  // capture response
  let clicked = r.clicked_segment;
  let r = ui.breadcrumb(&segments).separator(" > ").show(); // custom separator
  ```

- **`refactor(widgets-input)` — `spinner` / `progress` / `progress_bar` / `progress_bar_colored` now return `Response` (#212)** — these widgets previously returned `&mut Self` (a builder-chain shim). They now return `Response` so callers can detect hover, attach tooltips, or implement click-to-set scrubbers. `toast` continues to return `&mut Self` (no meaningful single rect — purely visual overlay).

  Migration: code that ignored the return value still compiles; the `#[must_use]` attribute on `Response` will warn at the call site. The recommended fix is `let _ = ui.progress(0.5);`. Code that chained builder-style methods (e.g. `ui.spinner(&s).fg(theme.primary)`) must split into two statements:
  ```rust
  // before:
  ui.spinner(&s).fg(theme.primary);
  // after:
  let _ = ui.spinner(&s); // color is already theme.primary; if you need a different color, render manually.
  ```

## [0.19.3] — 2026-04-27

Patch release covering 11 v0.19.x patch-safe issues plus 6 cross-cutting
extensions framing SLT in terms of broader UI library patterns (CSS / Flutter /
React Native positioning, performance budget, migration guidance, visual
snapshot regression infrastructure).

### Added

- **`feat(layout)` — `Anchor` enum + `overlay_at` / `modal_at`** (#200) — 9-cell positioning (`TopLeft`, `TopCenter`, …, `BottomRight`). Maps to CSS `place-self`, Flutter `Align(alignment:)`, React Native `position: absolute`.
- **`feat(layout)` — `overlay_at_offset(anchor, dx, dy, …)` / `modal_at_offset(…)`** — CSS `inset`-style offset on top of 9-cell anchor. Sign convention: positive `(dx, dy)` always inset toward viewport center. Mapping documented in `docs/POSITIONING.md`.
- **`feat(layout)` — `DebugLayer::{All, TopMost, BaseOnly}`** (#201) + `Context::set_debug_layer` / `debug_layer()` — F12 overlay scoped to a single layer. `All` is the default → no API call needed for the reported case.
- **`feat(api)` — `min_h` / `max_h` breakpoint variants** (#147) — `xs_min_h` / `sm_min_h` / `md_min_h` / `lg_min_h` / `xl_min_h` / `min_h_at` and same for `max_h`. Symmetric with `min_w` / `max_w` breakpoint coverage.
- **`feat(skill)` — `.claude/skills/slt-migration/SKILL.md`** (398 lines) — Migration skill mapping `ratatui` / `cursive` / `textual` → SLT with grep-verified API references.
- **`feat(test)` — `tests/visual_snapshots.rs` + 5 baselines** — Visual snapshot regression infrastructure using `insta`. Catches layout drift, border render bugs, theme color shifts, CJK width issues. Baselines: `demo`, `demo_dashboard`, `demo_cjk`, `demo_infoviz`, `demo_overlay_anchor`.
- **`docs(positioning)` — `docs/POSITIONING.md`** (286 lines) — CSS `place-self` / Flutter `Align`+`Positioned` / React Native `position: absolute` ↔ SLT `Anchor` mapping with migration recipes.
- **`docs(performance)` — `docs/PERFORMANCE.md`** (336 lines) — 60 fps frame budget, allocation budget, 6 optimization patterns, comparison vs React / Flutter / UIKit / ratatui, regression detection workflow.
- **`docs(migration)` — `docs/MIGRATION.md`** (234 lines) — v0.19 → v0.20 migration guide with deprecation table + sed-based codemod + comparison vs React / Vue / Angular / Flutter migration tooling.
- **`example` — `examples/demo_overlay_anchor.rs`** — 9 anchor positions + 4 inset corners using `overlay_at_offset`.

### Fixes

- **`fix(layout)` overlay `align(End)/justify(End)` rendered at center** (#200 part 2) — root cause in `src/layout/flexbox.rs`: overlay sizing block hard-coded shrink-and-center, starving any inner `grow`. New `any_grow` heuristic expands the wrapper to full area when a child has `grow > 0`; legacy behavior preserved otherwise.
- **`fix(layout)` `container.grow(1).draw(|buf, rect|)` inside overlay didn't render** (#200 part 3) — same root cause: 0×0 wrapper rect was being skipped. Same fix resolves both bugs together.
- **`fix(layout)` F12 debug overlay skipped `node.overlays`** (#201 part A) — `render_debug_overlay` now walks both `node.children` and `node.overlays`, matching `count_leaf_widgets`. Default-on; no API call needed.

### Perf

- **`perf(container)` integer `isqrt` for `filled_circle`** (#146) — Newton's method replaces `f64::sqrt()` round-trip. MSRV 1.81 blocks `u64::isqrt` (1.84+); migrate when MSRV bumps.
- **`perf(layout)` `LayoutNode` size 432 → 320 bytes (~26 % reduction)** (#153) — 6 text-only fields extracted into `Box<TextNodeData>`. Spacer / Container / RawDraw nodes (the majority) now pay 8 bytes (`Option<Box<…>>`) instead of ~120 bytes of always-`None` fields. `const _ASSERT_LAYOUT_NODE_SIZE` regression guard at `tree.rs:3-15`.
- **`perf(layout)` `commands` Vec capacity reused via `FrameState.commands_buf`** (#150) — eliminates per-frame Vec allocation in `Context::new`.
- **`perf(layout)` `FrameData` Vec capacity reused via `&mut FrameData`** (#155) — `collect_all` signature changed to `(&LayoutNode, &mut FrameData)`. 8 Vec allocations per frame eliminated.
- **`perf(layout)` `wrap_segments` `line_segs` capacity hint** (#157) — `Vec::with_capacity(segments.len().min(16))` reduces early growth churn on text wrap path.
- **`perf(layout)` viewport bound check before bottom border corner** (#162) — gates `set_char` on `bottom_i < viewport_bottom`. No functional change (OOB writes were silently skipped); saves up to 2 `set_char` per scrolled border frame.

### Refactor

- **`refactor(api)` deprecate long-form aliases** (#148) — `pad()` / `min_width()` / `max_width()` / `min_height()` / `max_height()` are now `#[deprecated(since = "0.20.0")]`. Use short forms: `p()` / `min_w()` / `max_w()` / `min_h()` / `max_h()`. Internal callers updated. Migration guide in `docs/MIGRATION.md`.
- **`refactor(debug)` F12 per-layer color tagging** — Base = green family, Overlay = red, Modal = blue. Status bar adds breakdown: `14 widgets (8 base, 5 overlay, 1 modal)`. Inspired by Chrome DevTools / React DevTools / Flutter Inspector layer color conventions.
- **`refactor(layout)` `group_name: Option<Arc<str>>` confirmed in `LayoutNode`** (#152) — already shipped earlier in v0.19.x; collect-side conversion is now a pointer bump (atomic increment) rather than heap alloc.

### Docs

- **`docs(skill)` SLT skill (`.claude/skills/slt/`) v0.19.x sync** — v0.19.0 component DX (`provide` / `use_context` / `use_state_named` / `with_if`), `RichLogState` bounded default, `ThemeBuilder` `const fn`, `EventBuilder` v0.19.1 chain wrappers.
- **`docs(audit)` 17 docs files audited and synced to v0.19.x** — BLOCKING: `AppCtx` `'static` lifetime fix in AI_GUIDE / COOKBOOK examples (owned `Theme` via `*ui.theme()` Copy pattern, mirroring `examples/demo_website.rs`). HIGH: 16 leaked GitHub issue refs scrubbed from prose. MEDIUM: `COMPLETE_REFERENCE` version banner update, `WIDGETS` separator path corrected, `EXAMPLES` `demo_cjk` row added with audit prose cleanup, `llms.txt` `try_get` signature corrected and `demo_website` / `demo_cjk` added to examples list.
- **`docs(testing)` visual snapshot regression workflow** — section in `docs/TESTING.md` covering `cargo test --test visual_snapshots`, `cargo insta review` flow, scope of detection.
- **`docs(debugging)` F12 layer-color reading guide** — section in `docs/DEBUGGING.md` describing color tagging and status-line breakdown.

### Tests

- **7 new regression tests** for #200 (overlay anchor + 2 bug fixes) and #201 (F12 walks overlays, layer color distinction, count breakdown).
- **5 visual snapshot baselines** committed in `tests/snapshots/visual__*.snap`.

### Asset cleanup

- Removed orphan assets (~6.1 MB): `assets/tui-builders-demo.gif`, `assets/demo_tetris.png`, `examples/demo_wiki.rs` (depended on private `assets/blackpink/`, broke external builds).

### Notes

This release closes the v0.19.x perf / refactor backlog (11 patch-safe issues) plus pairs with the external reporter promise on #200 / #201. Breaking-change issues (#98, #134, #149, #161, #184, #192, #193) remain deferred to v0.20.0. #102 (textarea undo / redo) remains blocked on `cargo-semver-checks` private-field rule; #171 (line-hash flush skip) remains blocked on bench gate. 3-pass review (5 author agents → 10 independent reviewers → 5 post-fix reviewers) per group; full Core + Extended Gate green at tag.

## [0.19.2] — 2026-04-27

Patch release covering 34 v0.19.x issues plus two long-standing visual regressions
caught during demo validation.

### Fixes (Visual regressions)

- **Bordered container title overdraws the top horizontal bar with spaces** — regression introduced in v0.19.1 (#160) when the CJK title clamp added a blank-pad pass that overwrote `─` cells with `' '`. ASCII titles like `cargo-slt` lost the surrounding `──` and rendered as `╭─cargo-slt           ╮` instead of `╭─cargo-slt──────╮`. The clamp now relies on `chars.h` (the original horizontal bar character) being already in place; only the clamped-title char is overwritten. CJK truncation correctness (the original purpose of #160) is preserved by the `UnicodeWidthChar` loop.
- **`text_input()` claims all available vertical space in its parent column (regression dating to v0.17)** — `text_input_colored` always called `.grow(1)` on its bordered container, so a single-line input inside `bordered("Packages").p(1).grow(1).col(...)` would expand to fill the column and push siblings off-screen. Removed the implicit grow. Cross-axis stretch via the parent column still gives the input the full row width as before.

### Added

- **`examples/demo_cjk.rs`** — multi-language demo covering CJK title truncation, mixed Korean / Chinese / Japanese body wrap, narrow-clamp title boxes (12-cell width), and CJK form fields. Pins both regressions above and serves as a manual visual gate for future title-clamp / wrap changes.
- **`feat(style)` — `ContainerStyle::mx(value)` / `my(value)`** (#108) — Tailwind-style horizontal/vertical margin shorthands.
- **`feat(style)` — `Modifiers::remove(other)`** (#111) — opposite of `insert()`.
- **`feat(theme)` — `Theme::builder_from(base)` and `Theme::light_builder()`** (#110) — start a `ThemeBuilder` from any `Theme` or from the `light` preset, instead of having to copy/reapply every field.
- **`feat(theme)` — `ThemeBuilder` methods are `const fn`** (#109) — themes can now be defined in a `const` context for compile-time evaluation.
- **`feat(widgets-display)` — `breadcrumb_response()` / `breadcrumb_response_with()`** (#182) — returns `(Response, Option<usize>)` so callers can read both the click index and the underlying interaction state.
- **`feat(widgets-input)` — textarea kill-line (Ctrl+K) and word jump (Ctrl/Alt + ←/→)** (#103) — standard Emacs-style line and word movement on the multi-line input.

### Fixes

- **`fix(viz)` sixel auto-detection false positive on `xterm-256color`** (#116) — substring `"xterm"` previously fired on macOS Terminal, VS Code, and most SSH clients, none of which speak sixel. Replaced with an exact-match list (`mlterm`, `foot`, `yaft`, `xterm-256color-sixel`) plus the `"sixel"` substring catch-all and `SLT_FORCE_SIXEL=1` opt-in for patched builds.
- **`fix(widgets-display)` `separator()` 200-char hardcoded string causes per-frame allocation and overflow** (#177) — `OnceLock`-cached `SEP_LINE` initialized once per process; `set_string` clip truncates the trailing chars on narrow terminals. Was already in place via #160 prep; this release closes the tracking issue.
- **`fix(widgets-feedback)` `RichLogState::new()` defaults to unbounded entry accumulation** (#191) — bounded default of 10000 entries; `RichLogState::unbounded()` is the new opt-in for explicit unbounded callers.
- **`fix(widgets-interactive)` `tabs` mouse `x - rect.x` underflow panic in debug builds** (#196) — `saturating_sub` on the offset.

### Perf

- **`perf(chart)` flat `Vec<T>` for plot buffers** (#117) — `plot_chars` and `plot_styles` are now contiguous `Vec<T>` instead of `Vec<Vec<T>>`. Removes per-row indirection and shrinks the per-frame allocation count.
- **`perf(viz)` `squarify_recursive` no per-iter `Vec::clone`** (#115) — incremental sum / pos-min / pos-max / pos-count tracking via a closed-form `worst_ratio_incremental`. Inner loop is now alloc-free.
- **`perf(viz)` `treemap` sort uses `total_cmp`** (#121) — replaces the `partial_cmp + NaN fallback` pattern, removing one branch per comparison.
- **`perf(viz)` candlestick body renders at half-cell precision** (#123, closes #120) — body cells now emit `█` / `▀` / `▄` based on price-edge half-cell membership instead of full-cell snapping. Doc updated.
- **`perf(viz)` `blend_color` lifted to a module-level helper** (#119) — eliminated three copies of the same closure.
- **`perf(widgets-input)` `SpinnerState` static frame data** (#99) — `frames: Vec<char>` → `&'static [char]`. Removes the per-state heap allocation; constructor is now `const fn`-friendly.
- **`perf(widgets-interactive)` `CommandPaletteState::filtered_indices` cache** (#101) — `fuzzy_score` no longer runs twice per render. Cache is invalidated on `toggle()`.
- **`perf(widgets-interactive)` `parse_inline_segments` byte-index scan** (#176) — markdown inline tokens (`**`, `*`, `` ` ``) are scanned via byte indices into `text.as_bytes()` instead of `chars[i+N..].iter().collect::<String>()`. Multi-byte characters in `inner` are never split.
- **`perf(widgets-interactive)` `recompute_widths` dirty-flag short-circuit** (#195) — table column widths are only recomputed when the items vector or filter actually changed, instead of once per frame.
- **`perf(widgets-interactive)` `collect_grid_elements` extracted** (#194) — 41-line duplicate between `grid()` and `grid_with()` lifted into a shared free function.
- **`perf(hooks)` single `downcast_mut` in `use_memo` cache-hit path** (#133) — eliminates the redundant second `downcast_ref` after key comparison; type mismatch panics with the hook index instead of silently overwriting.
- **`perf(events)` `SmallVec<[usize; 8]>` in `consume_activation_keys`** (#135) — typical button activation queues 0-2 indices; the 8-slot stack buffer keeps these allocation-free.
- **`perf(table)` extract `let visible = state.visible_indices()` local binding in `table_visible_len`** (#140) — avoids re-traversing the filter chain inside the loop.
- **`perf(widgets-display)` `streaming_text` no per-frame content clone** (#178) — caller buffer borrowed via `&str` instead of cloned into `Command::Text`.
- **`perf(widgets-display)` `scrollbar` static cell glyphs** (#179) — `'█'.to_string()` / `'│'.to_string()` per-cell allocations replaced with `const THUMB: &str / const TRACK: &str`.
- **`perf(widgets-display)` `code_block_numbered` gutter via `ilog10`** (#180) — gutter width derived from `lines.len().ilog10()` instead of `format!("{}", lines.len()).len()`.
- **`perf(widgets-display)` `definition_list` manual padding** (#181) — eliminates the per-row `format!()` for right-aligned key padding.
- **`perf(terminal)` `extract_selection_text` `truncate(trim_end().len())`** (#173) — drops the trailing `to_string()` reallocation.

### Refactor

- **`refactor(widgets-display)` `separator()` moved from `widgets_interactive/events.rs` to `widgets_display/layout.rs`** (#183) — same `impl Context` so the public call site is unchanged. Restores topical placement (separator is a display widget, not an event helper).
- **`refactor(viz)` `blend_color` helper extracted** (#119) — see Perf above; flagged as refactor in the issue tracker.

### Docs

- **`docs(buffer)` `Buffer::diff()` documents per-call `Vec` allocation cost and hot-path warning** (#170).
- **`docs(style)` `Align::Start` clarifies CSS-stretch semantics** (#165) — documents the `flex-start` vs CSS-stretch divergence.

### Tests

- **`test(cell)` compile-time `Cell` size assertion** (#167) — `const _: () = assert!(size_of::<Cell>() <= N);` catches accidental field-bloat regressions at build time.

### Closed (already implemented)

- #132, #125, #136, #138, #118, #177, #179 — verified that the working code already matches the proposed solution; closed without further changes.

### Deferred to v0.19.3

- **#102** (textarea undo / redo Ctrl+Z / Ctrl+Y) — landed during the wave but reverted: the implementation requires three new `pub(crate)` fields on `TextareaState`, and `cargo-semver-checks` reports `constructible_struct_adds_private_field` as a major-version break. v0.19.1 followed the same constraint for #94 (deferred to v0.20.0) — this is the same constraint applied here. Will re-apply alongside #94 in the v0.20.0 textarea state revision (or, if patch-safe, by gating history behind a separate state type that the textarea looks up via `use_state_named`).
- **#171** (`terminal` per-row hash skip in `flush_buffer_diff`) — landed during the wave but reverted: the issue body's own bench gate (`< 50µs → NO-GO`) was not met, and a regression test caught a row-skip case where the dirty-flag interaction lost a changed row. Will re-evaluate once a dedicated bench rig lands.
- **#150 / #152 / #153 / #155 / #157 / #162** (layout perf — commands buffer reuse, `group_name → Arc<str>`, `LayoutNode::TextData` boxing, `FrameData` reuse, `wrap_segments` scratch, viewport bound check) — landed but reverted while triaging the unrelated v0.19.1 title-clamp regression. Will re-apply on top of the title fix in v0.19.3 with isolated visual gates.
- **#146 / #147 / #148** (container — `filled_circle` `isqrt`, `min_h` / `max_h` breakpoint variants, deprecation of long-form aliases) — same triage cycle as the layout perf set; re-apply in v0.19.3.

## [0.19.1] — 2026-04-27

### Fixes (Blocker)

- **`rgb_to_ansi256` u8 overflow at `r=g=b=248`** (#104) — `232u8 + 24u8` wrapped, panicking in debug builds and silently mapping near-white grayscale to `Color::Indexed(0)` (Black) in release. Inclusive boundary `r >= 248` closes the gap. Adds 256³ exhaustive panic-free regression test.
- **`treemap` label byte-slicing panic on multibyte input** (#112) — `&item.label[..max_label_w]` cut into the middle of CJK and emoji characters, raising `byte index N is not a char boundary`. Replaced with `char_indices` + `UnicodeWidthChar` truncation; label centering now uses display width via `UnicodeWidthStr`.

### Fixes (Critical)

- **`textarea` paste with `max_length` rescans every line per character** (#91) — previously `O(n²)` over paste length × line count. Hoisted `total_chars` once per paste, and the newline branch now also respects `max_length` (secondary bug).
- **WCAG luminance must apply sRGB gamma linearization** (#105) — `Color::luminance()` now linearizes via the sRGB inverse transfer function before applying BT.709 weights. `contrast_fg` threshold corrected from `0.5` to the WCAG `0.179`. Dracula purple, Solarized base1, and similar mid-tones now route to the correct contrasting foreground.
- **`syntax::highlight_code` allocates `Highlighter` per call** (#113) — switched to a `thread_local! RefCell<Highlighter>` so the parser is reused across frames in the single-threaded event loop.
- **`Spring` damping > 1.0 diverges, damping == 1.0 oscillates forever** (#124) — added `debug_assert!` validating `damping ∈ (0, 1)` in `Spring::new`. Doc clarifies that the parameter is the per-tick velocity multiplier, not the standard ODE damping ratio ζ.
- **`group("name").scrollable(...)` silently drops hover/focus registration** (#141) — `BeginScrollableArgs` now carries `group_name`; `tree.rs` propagates it onto the layout node so `is_group_hovered`/`is_group_focused` work for scrollable containers.
- **`BeginScrollableArgs` ignored 5 container fields** (#142) — `bg_color`, `align`, `align_self`, `justify`, `gap` are now passed through and applied; previously hard-coded defaults silently overrode the builder chain.
- **`flexbox` grow children with `max_width`/`max_height` left a gap** (#159) — sibling position now advances by post-clamp `child.size.0`/`child.size.1` plus margin, not the pre-clamp share.
- **Border title truncation breaks on CJK** (#160) — `chars().take(n)` (code-point count) replaced with `UnicodeWidthChar`-based display-width loop matching `truncate_with_ellipsis`. Title clamp also accounts for the right corner cell.
- **`Rect::area()` u32 multiplication can wrap to 0** (#166) — `saturating_mul` prevents `Buffer::empty(rect)` from allocating a zero-sized buffer for hostile/test dimensions on WASM and 32-bit targets.
- **`stdout` not buffered → one write syscall per ANSI command** (#172) — `Terminal` and `InlineTerminal` now wrap `stdout` in `BufWriter::with_capacity(65536, _)`; `TerminalSessionGuard` accepts `&mut impl Write`. A single `flush()` per frame replaces dozens of `write_all` calls.
- **`image()` emits 841 commands/frame for a 40×20 image** (#174) — replaced the per-pixel `Command::Text` row-container nesting with a single `container().draw(move |buf, rect| { ... })` (matches `kitty_image`/`big_text`). 841 commands → 1 RawDraw, 800 String allocations/frame eliminated.
- **`confirm()` `[No]` hit region was unbounded to the right** (#175) — added `no_end = no_start + 4` and the `mx < no_end` check; click-driven hit-test no longer registers as `[No]` for clicks anywhere right of the prompt.

### Fixes (Warning, batched)

- **`use_state_named_with` double `HashMap` lookup** (#137) — switched to the `entry` API.
- **`use_memo` redundant `downcast_ref`** (#138) — single downcast on cache hit; type mismatch on existing slot now panics with hook index and expected type, instead of silently overwriting.
- **`ContextCheckpoint` no longer deep-clones `pending_tooltips`** (#138) — the queue is moved out and restored, with a per-checkpoint `pending_tooltips_len` so panic recovery truncates rather than clears.
- **`group_stack` and group rect/focus paths now use `Arc<str>`** (#139) — name materialized once per `group()` call; descendants `Arc::clone` instead of allocating per node.
- **`screen()` HashMap key switched to `&'static str`** (#136) — fewer allocations for screen lifecycle hooks. (Non-breaking variant; the `String` overload remains available.)
- **`consume_activation_keys` uses inline scratch** (#136) — typical 1–2 active keys no longer trigger heap allocation.
- **`render_notifications` reuses scratch `Vec`** (#136) — frame-rate path no longer allocates when notifications are empty.
- **`is_group_hovered`/`is_group_focused` cache** (#136) — switched to a `HashSet<Arc<str>>` lookup parallel to the rect list.
- **`TextInputState::clone()` documents validator drop** (#92) — explicit doc note; clone returns a no-validator copy by design (validators are `Box<dyn Fn>` and cannot be cloned).
- **`text_input` `matched_suggestions` invalidation** (#93) — `suggestions_dirty` flag is set on Char/Backspace/Delete/paste; suggestions recompute exactly when `state.value` changes within a key burst.
- **`textarea` change detection via lines comparison** (#94) — `response.changed` now reflects whether `state.lines` differs from the pre-frame snapshot. The faster dirty-flag path (#95) is deferred to v0.20.0 because adding the field is not patch-safe under cargo-semver-checks (struct literal compatibility).
- **`textarea` `visual_lines` reused on idle frames** — when `state.lines == pre_lines`, the pre-event `pre_vlines` is reused; mutation frames rebuild. No new state field required.
- **`ListState::set_filter` uses cached lowercase items** (#96) — eliminates per-keystroke `to_lowercase()` over the whole item set.
- **`slider_with_step(label, value, range, step)`** (#97) — additive method that takes an explicit step; the existing `slider()` keeps the `span/20` default.
- **`rgb_to_ansi16` saturated colors map to standard ANSI** (#107) — pure primaries (`min == 0`) route to `Red/Green/Blue/...`; only desaturated and lifted tones (e.g. `255, 85, 85`) become `Light*` variants. Bright/standard split now uses `max >= 200 && min >= 64` instead of WCAG luminance.
- **Nord, Solarized Dark, and Solarized Light theme `text_dim` no longer collides with `border`** (#106) — distinct values restore the visual hierarchy in default themes.
- **`Stagger::is_all_done()` and `is_done()` semantics** (#127) — new method reports completion across all items rather than the last-sampled one.
- **`bind_code_mod(KeyCode, KeyModifiers, &str)`** (#128) — additive `KeyMap` builder for non-`char` keys with modifiers (`Ctrl+Enter`, `Alt+Up`, etc.).
- **Braille dot bit constants deduplicated** (#114) — `widgets_viz.rs` line chart now imports `BRAILLE_LEFT_BITS`/`BRAILLE_RIGHT_BITS` from `chart::braille` instead of redeclaring them; eliminates the silent-divergence risk on future edits.
- **`Keyframes::segment_easing` debug-asserts on out-of-range index** (#130) — release builds still ignore silently (preserving the panic-free guarantee), but builder-order mistakes now surface immediately in development.
- **`treemap` byte-slice fix** (#112) — see Blocker section.
- **`commands` Vec reused across frames via `FrameState.commands_buf`** (#143) — eliminates the per-`Context::new()` allocation.
- **`is_scrollable` branch merge in `collect.rs`** (#144) — single conditional path keeps `scroll_infos`/`scroll_rects` pairing invariant explicit.
- **`group_name` switched to `Option<Arc<str>>` in build path** (#145) — completes the `Arc<str>` migration started in v0.18.1.
- **Buffer/`set_string_inner` dedup** (#169) — the OSC 8 and non-linked paths share an inner helper; the duplicated branches diverged on minor edge cases (URL validation gating).
- **`is_valid_osc8_url(&str) -> bool`** (#168) — separate from `sanitize_osc8_url(&str) -> Option<CompactString>`; URL validation no longer allocates a `String` only to drop it.
- **`Rect::area()` saturating fix** (#166) — see Critical section.
- **`separator()` uses `area_width` and does not stretch in column layouts** (#163) — restored `grow: 0` (column layouts were stretching the separator vertically); buffer clipping handles the cached 200-cell fill on narrow terminals.
- **`scrollbar` thumb/track use `&'static str`** (#164) — eliminates `char.to_string()` per visible cell.
- **`divider_text` symmetric label centering** (#186) — replaced `left_len = 4` with `total / 2` so the label sits centered; on odd widths the right separator is one cell longer.
- **`tree()` and `directory_tree()` redundant `flatten()` per keypress** (#190) — hoisted `entries` out of the key-event loop; up/down/left/right arms now reuse the outer flatten snapshot. Single O(n) DFS per keypress instead of two.
- **`streaming_markdown` skips `code_block_lang` writes when unchanged** (#187) — guards the unconditional `state.code_block_lang = ...` assignment, eliminating the String drop+clone on idle frames between code-block transitions.
- **`form_field` no longer clones `field.label` per frame** (#189) — `as_str()` borrow + `&str` for the validation error path; eliminates two String allocations per form field render.
- **`definition_list` and `divider_text` use short `UnicodeWidthStr::width(...)`** (#185) — `unicode_width::UnicodeWidthStr::*` fully-qualified path replaced with the in-scope import.
- **Doc duplicate paragraphs on `list()`, `table()`, `button()`, `tabs()`** (#197) — merged duplicate `///` blocks; rustdoc no longer renders two near-identical descriptions on docs.rs.
- **Modal doc example used `if ui.button(...)` as `bool`** (#188) — switched to `.clicked` and a runnable `no_run` block driven by `slt::run`.
- **Layout tree depth guard** (#154) — `collect_all_inner`, `compute_inner`, and `render_inner` now thread an explicit depth counter and panic at `512` to prevent stack overflow on adversarial inputs. Build path already had a guard.
- **`LayoutNode::raw_draw(...)` constructor** (#156) — replaces the inline 34-field literal in `build_children` for `Command::RawDraw`; the test-only `collect_raw_draw_rects` walker (#158) is removed and its check folded into `collect_all_clips_raw_draw_to_scroll_viewport`.
- **`is_scrollable` branch merge in `collect.rs`** (#151) — single conditional path keeps the `scroll_infos`/`scroll_rects` pairing invariant explicit.
- **`run_async_loop` messages `Vec` hoisted** (#83 / a1-003) — cleared and reused across iterations rather than reallocated.
- **`InlineTerminal::new` honors `RunConfig::kitty_keyboard`** (#84 / a1-004) — flag was previously hardcoded `false`, silently ignoring the user setting in inline/static modes.
- **F12, mouse, and resize event passes consolidated** (#86 / a1-006) — `events: &[Event]` is now scanned once instead of three times per frame.
- **`update_last_mouse_pos` runs after `clear_frame_layout_cache`** (#90 / a1-010) — fixes a frame ordering edge case on simultaneous resize + mouse events.

### Fixes (Nit, batched)

- `frame_owned(events: Vec<Event>)` exposes a zero-copy public path for custom backends; `frame(&[Event])` retained (#81).
- FPS cap math accounts for `poll_events` blocking time so `tick_rate=16ms` + `max_fps=60` no longer caps below the configured rate (#82).
- `RunConfig::scroll_alignment_assert` downgraded to `debug_assert_eq!` (#85).
- `RunConfig::no_fps_cap()` builder method (#87).
- `set_terminal_title` flushes stdout (#88).
- 7 undocumented `pub mod` declarations gained doc comments (#89).
- `progress_bar_colored` uses `String::with_capacity` (#100).
- Theme `bright` palette restored on the `rgb_to_ansi16` path (#107).
- `MouseEvent::pixel_x` / `pixel_y` doc clarifies they are always `None` with the crossterm backend; reserved for future Kitty/WASM sub-cell precision (#129).
- `EventBuilder::mouse_up` / `drag` / `key_release` / `focus_gained` / `focus_lost` chain wrappers in `test_utils` (#131).

### Tests

- All fixes ship with regression tests; `cargo test --all-features` passes 13 binaries / 530+ test cases on `release/v0.19.1`.

### Notes

This release is a non-breaking patch wave. Public API surface is unchanged; the `Context::pending_tooltips` field migration is `pub(crate)` only.

## [0.19.0] — 2026-04-21

### Features

- **`ui.provide(value, |ui| ...)` + `ui.use_context::<T>()` + `ui.try_use_context::<T>()`** — scoped context injection for values that cross 3+ scope levels (theme, user, feature flags). No more threading `&Theme`, `&mut ToastState`, `tick` through every `render_*` parameter. Nested `provide` of the same type shadows outer (LIFO). Panic-safe pop via `std::panic::catch_unwind` + `AssertUnwindSafe`; `ContextCheckpoint` also tracks `context_stack_len` so `error_boundary` correctly unwinds partially-pushed context values. Closes #66.
- **`ui.use_state_named(id)` + `ui.use_state_named_with(id, init)`** — component-local state keyed by a stable `&'static str` id. Safe inside conditional rendering (unlike order-based `use_state`). Reusable component functions can now own internal state (expand/collapse, pagination cursor, filter mode) without requiring the caller to allocate a state struct. State handle is the existing `State<T>` type via an internal `StateKey::Named(&'static str)` discriminant — no new public type. Closes #71.
- **`.with_if(cond, modifier)` + `.with(modifier)`** — fluent conditional styling on text and `ContainerBuilder`. Compresses the 8-line `if cond { t.bold(); t.fg(Color::Red); }` pattern into one chained call. Two signatures: text uses `FnOnce(&mut Self)` (mutable-handle style to match existing text modifiers), container uses `FnOnce(Self) -> Self` (by-value to match existing builder idiom). Closes #68.

### Documentation

- **`docs/PATTERNS.md`** — new `## Components` section (~250 lines) covering "Components as Functions" (canonical pattern), "Component-local State with `use_state_named`", "Context Injection with `ui.provide` / `ui.use_context`", "Conditional Styling with `.with_if`", plus a `When to use which` comparison table and an `Anti-patterns` closer. Cross-links to COOKBOOK.md, STATE_APIS.md, COMPLETE_REFERENCE.md. Closes #72.
- **`examples/demo_website.rs`** — refactored to showcase the new APIs. Root closure calls `ui.provide(AppState { theme, tick }, |ui| ...)`; `render_home` / `render_docs` / etc. read theme and tick via `ui.use_context::<AppState>()` instead of receiving them as parameters. Mutation-heavy sections retain explicit `&mut` params for clarity (context for reads, explicit params for writes). Closes #75.

### Tests

- `tests/context_provider.rs` (8 tests) — round-trip, nested same-type shadowing, two different types coexisting, `try_use_context` None/Some, `use_context` panics when missing, stack pops after closure returns, `provide` returns body's value.
- `tests/use_state_named.rs` (6 tests) — persistence across frames, independent state for different ids, same-id sharing semantics, `Default::default()` init path, type-mismatch panic, safe inside conditional rendering.
- `tests/with_if.rs` (8 tests) — true/false branches on text and container, chained composition, `.with` unconditional variant.
- `tests/v0_19_api_integration.rs` (10 tests) — end-to-end combinations of all three APIs together.

### Semver

Additive only; no breaking changes. `cargo-semver-checks` verifies compatibility.

## [0.18.2] — 2026-04-21

### Performance

- **`flush_buffer_diff` run-length coalescing** — consecutive changed cells in the same row that share style, hyperlink, and column adjacency are now emitted as a single `Print(run)` instead of per-cell `Print`. The cursor-move + style-delta happens once per run. Estimated 200×60 full-redraw reduces `queue!` calls from ~12000 to ~2000 — 3-5x flush-path speedup expected on redraw-heavy frames (e.g., `demo_fire`). Closes #62.
- **`Command` enum size reduction** — `Command::BeginContainer` and `Command::BeginScrollable` fat variants now wrap `Box<BeginContainerArgs>` / `Box<BeginScrollableArgs>`. Enum size drops from ~200 bytes to ≤ 128 (new `size_of::<Command>()` regression test asserts this). 18 call sites updated; external public API unchanged. Closes #64.
- **`flexbox::layout_row` / `layout_column` inline scratch** — introduced `U32Stack` (inline `[u32; 16]` + heap overflow) to avoid allocating `Vec<u32>` x4 per call. Eliminates ~4 allocations per flexbox call for child counts ≤ 16 (typical case); deep nested dashboards see ~15-30% layout-step speedup. Closes #67.

### Benchmarks

- **`bench_flush_full_redraw_200x60` + `bench_flush_sparse_change_200x60`** — new criterion benches measuring actual stdout-flush cost into a `Vec<u8>` sink. Adds one `#[doc(hidden)] pub fn __bench_flush_buffer_diff` helper that wraps the private `flush_buffer_diff` for hermetic measurement. Closes #70.

### Documentation

- **`docs/ARCHITECTURE.md`** — pipeline redescribed accurately as **four top-level DFS passes** (build_tree → flexbox → collect_all → render), not "single DFS". Added `The collect_all consolidation` subsection explaining the real improvement: the collect phase went from 7 sub-walks to 1, reducing the total frame work from 10 traversals to 4.
- **`README.md`** + **localized READMEs (zh-CN, es, ja, ko)** + **`docs/COMPLETE_REFERENCE.md`** — matching language updates to describe the four-stage pipeline. Closes #73.

## [0.18.1] — 2026-04-21

### Documentation

- **`docs/COOKBOOK.md`** — five copy-paste app recipes (login form with validation, data table with search + sort, modal + toast confirmation, real-time dashboard with charts, file picker with preview). Each recipe has a matching runnable example at `examples/cookbook_<name>.rs`. Closes #59.
- **`docs/PREVIOUS_FRAME_GUIDE.md`** — Frame N vs N+1 timeline, when `Response.rect` is valid, `if ui.tick() > 0` idiom, common pitfalls (flicker, focus, animation target). Closes #60.
- **`docs/STATE_APIS.md`** — every public `*State` type with full field + method reference (1028 lines). Previously WIDGETS.md only listed fields; AI agents couldn't discover methods like `.validate()`, `.toggle_sort()`, `.set_filter()`. Closes #61.
- **`docs/llms.txt`** + **`docs/COMPLETE_REFERENCE.md`** — llms.txt manifest and single-file ~1500-line condensed reference optimized for LLM context windows. Closes #63.
- **`.claude/skills/slt/`** — Claude Code skill embedded in the repo. Provides `/slt` authoring guidance when Claude Code runs inside this project. Closes #65.

### Safety

- **`Buffer::kitty_clip_info_stack`** — replaced `Option<(u32, u32)>` with a push/pop `Vec<KittyClipInfo>`. Nested raw-draw callbacks no longer silently clobber outer clip state. Callback invocation wraps a `KittyClipGuard` (RAII `Drop`) so the stack pops even on panic. A `debug_assert!` enforces empty-stack-at-end-of-frame. Closes #69.

### Performance

- **`wrap_lines` / `wrap_segments`** — rewritten as single-pass scans over byte-index ranges. Eliminates per-word `String` reallocation via `mem::take`, eliminates the intermediate `Vec<(char, Style)>` in `wrap_segments`. Allocation count drops from roughly O(words) to O(lines). No signature change; 14 new regression tests added. Closes #74.
- **`collect_all` group names** — `FrameData.group_rects` and `FrameData.focus_groups` switched from `String` to `Arc<str>`. Group names are materialized once per group container; descendant focus registrations inherit via pointer-bump `Arc::clone` instead of per-hit `String` allocation. `Context`/`LayoutFeedbackState` `prev_*` mirrors bumped to match. Closes #76.

### Infrastructure

- **`CLAUDE.md`** — prominent top-level release-workflow checklist (8 steps: local PRE-CI → branch → PR → wait CI → merge → tag → verify release → announce). Codifies the hard-won lesson that every step is mandatory, no "probably fine" shortcuts.

### Not planned

- **`render_inner` unicode-width cache** — investigation (#77) found the proposed optimization invalid. `LayoutNode.size.0` is the allocated box width from flexbox, not the text's unicode width; replacing `UnicodeWidthStr::width(text)` with `node.size.0` would break alignment (offset always 0) and truncation (`size.0 > size.0` always false). Closed as wontfix. A separate `text_pixel_width` field on `LayoutNode` would be the correct fix if CJK render cost becomes measurable.

## [0.18.0] — 2026-04-17

### Security

- **Terminal escape injection prevention** — `Buffer::set_string` / `set_string_linked` now replace C0 (`0x00–0x1F`), DEL (`0x7F`), and C1 (`0x80–0x9F`) control bytes with `U+FFFD` before writing into cells. Previously a zero-width control character pushed into `cell.symbol` was emitted verbatim at flush time, letting attacker-controlled strings (chat logs, file names, paste buffers) break out of their cells and execute arbitrary terminal commands — cursor moves, OSC 52 clipboard hijack, title spoof, OSC 8 link spoof. CVE-2003-0063-class bug closed.
- **OSC 8 hyperlink URL sanitization** — `sanitize_osc8_url()` rejects URLs containing control bytes, BEL, ESC, or exceeding 2 KiB. Applied at write time (`set_string_linked`) and at flush time (defense in depth for direct `Cell::hyperlink` writes). Prevents URL-borne OSC injection (`https://example.com\x07` trailer attacks).
- **Bracketed-paste DoS hardening** — paste payloads are capped at 1 MiB at `Event::Paste` construction; over-long payloads are truncated on a char boundary with an ellipsis. `TextInputState` insert loop is now O(n) (cached `char_count`) instead of O(n²) (`chars().count()` per inserted character) — a 1 GB paste previously hung for minutes. Pastes into text inputs also strip control bytes to preserve the no-newline invariant.
- **Image dimension bounds** — `HalfBlockImage::{from_dynamic, from_rgb}`, `normalize_rgba`, and `encode_sixel` reject inputs whose `width × height` exceeds `MAX_IMAGE_PIXELS` (16_777_216, ≈ 4096×4096). Prevents multi-GiB allocations from hostile inputs and fixes 32-bit overflow on WASM targets.
- **Cell symbol byte cap** — zero-width combining append into a cell's `symbol` now caps at `MAX_CELL_SYMBOL_BYTES` (32). Blocks the "a million combining marks balloon one cell" pattern.

### Features

- **`ColorDepth::NoColor`** — new variant respecting [`NO_COLOR`](https://no-color.org). `ColorDepth::detect()` returns `NoColor` when the `NO_COLOR` env var is set to any non-empty value; every color downsamples to `Color::Reset` and no SGR color codes are emitted.
- **Focus-change events independent of mouse** — `FocusGained` / `FocusLost` are enabled on every terminal session, not only when `RunConfig::mouse(true)`. Keyboard-only apps that pause animations or clear hover state on window blur get those events for free. Matches modern convention (zellij, helix, yazi).
- **`Buffer::try_get` / `try_get_mut`** — non-panicking counterparts to `get` / `get_mut`, returning `Option<&Cell>`. Use inside `draw()` closures where coordinates may come from mouse input or scroll offsets.
- **`ModeState::try_switch_mode`** — returns `bool` instead of panicking when the mode has not been registered. Panicking `switch_mode` stays for ergonomic use cases.
- **`ui.scroll_col` / `ui.scroll_row`** — shortcut for the `scrollable(state).grow(1).col(f)` pattern that appeared verbatim in 6+ examples.
- **`ContainerBuilder::draw_with<D: 'static>`** — passes owned per-frame data through to the deferred raw-draw closure as a borrow. Cleaner than manually `move`ing a snapshot binding into `draw()`.
- **`form_submit` rendered as `ButtonVariant::Primary`** — distinguishes the submit affordance from incidental buttons in the same form.
- **Snapshot testing docs** — `docs/TESTING.md` now has a dedicated "Snapshot testing with `insta`" section pointing at `tests/snapshots.rs` for ~10 live examples.

### Performance

- `TextInputState` paste path is O(n) instead of O(n²). At 1 MiB paste length this is the difference between an instant update and a multi-second hang.
- Paste memory cap (1 MiB) bounds the event queue under hostile paste floods.

### Breaking Changes

- **`Context::text_wrap()` removed** — deprecated since 0.15.4. Use `ui.text(s).wrap()`.
- **`Context::bar_chart_styled()` removed** — deprecated since 0.16.1. Use `ui.bar_chart_with(...)`.
- **Thinner crate-root re-exports** — the following are no longer at `slt::*`; import from `slt::anim::*` / `slt::chart::*` instead:
  - Easing: `ease_in_cubic`, `ease_in_out_cubic`, `ease_in_out_quad`, `ease_in_quad`, `ease_linear`, `ease_out_bounce`, `ease_out_cubic`, `ease_out_elastic`, `ease_out_quad`, `lerp`
  - Chart internals: `ChartRenderer`, `RenderedLine`, `ColorSpan`, `DatasetEntry`, `HistogramBuilder`, `GraphType`, `Axis`
  - All in-tree examples and docs already used the namespaced paths.
- `ColorDepth` gained a new variant (`NoColor`). Because the enum is `#[non_exhaustive]`, external pattern-matches already required a wildcard arm and should not break.

### Cleanup

- Removed dead debug markers `draw_debug_padding_markers` / `draw_debug_margin_markers` (`#[allow(dead_code)]` with zero call sites).
- Removed stale `bar_chart_styled` doc references in `docs/WIDGETS.md` and `widgets_viz.rs`.

### Tests

- Added 8 targeted security and API tests: control-char replacement in `set_string`, zero-width BEL rejection, OSC 8 URL validation, combining-char byte cap, `Buffer::try_get` bounds, `ModeState::try_switch_mode` behavior, image dimension rejection in `HalfBlockImage::from_rgb` and `encode_sixel`, `NoColor` downsampling. 232 lib tests + 252 snapshot tests + doctests all green.

## [0.17.1] — 2026-04-05

### Features

- **Raw event access** (#56)
  - `events()` — iterate unconsumed events with modal guard
  - `raw_events()` — iterate unconsumed events bypassing modal guard

- **Mouse drag/up convenience methods** (#54)
  - `mouse_drag()`, `mouse_up()` — left-button drag and release position
  - `mouse_down_button()`, `mouse_drag_button()`, `mouse_up_button()` — any button variant
  - `Event::mouse_drag()`, `Event::mouse_up()` — test event constructors

- **Per-column grid widths** (#55)
  - `GridColumn` enum — `Auto`, `Fixed(u32)`, `Grow(u16)`, `Percent(u8)`
  - `grid_with(&[GridColumn], f)` — grid layout with per-column width control

- **Clickable custom-drawn regions** (#52)
  - `draw_interactive()` — like `draw()` but returns `Response` with `clicked`/`hovered`
  - RawDraw nodes now correctly consume pending interaction IDs in the layout tree

### Bug Fixes

- **grid() InteractionMarker preservation** — interactive widgets (buttons, links) inside `grid()` and `grid_with()` now correctly retain their interaction markers instead of detaching them into separate cells

### Tests

- Added 9 new tests (222 total): mouse_drag, mouse_up, right-click detection, consumed flag filtering, events modal guard, draw_interactive hit-testing, draw backward compat, grid_with constraints

## [0.17.0] — 2026-04-04

### Breaking Changes

- **`Theme` is now `#[non_exhaustive]`** — use `Theme::builder()` or preset constructors instead of struct literal syntax (`Theme { ... ..Theme::dark() }`)
- **`screen()` takes `&mut ScreenState`** — the old `&ScreenState` signature is removed. Each screen now gets isolated hook and focus state.

### Features

- **Design Token System**
  - `Spacing` struct — consistent spacing scale (`xs/sm/md/lg/xl/xxl`) accessible via `ui.spacing()`
  - `ThemeColor` enum — semantic color tokens resolved via `theme.resolve(ThemeColor::Primary)` or `ui.color(ThemeColor::Surface)`
  - `Theme::contrast_text_on(bg)` — auto-select readable text color for any background
  - `Color::contrast_ratio(a, b)` — WCAG 2.1 contrast ratio computation
  - `Color::meets_contrast_aa(fg, bg)` — WCAG AA compliance check (ratio >= 4.5)
  - `Theme::overlay(color, alpha)` — blend color against theme background

- **Screen/Mode System**
  - Hook segment isolation — each `screen()` reserves an independent hook range, preventing `use_state` index collisions across screens
  - Per-screen focus preservation — focus index is saved/restored when switching screens
  - `ModeState` — named modes with independent screen stacks (`switch_mode()`, `screens()`, `screens_mut()`)

- **StyleSheet Evolution**
  - `ContainerStyle::extending(&BASE)` — inherit fields from a base style, override only what you need
  - `theme_bg(ThemeColor)`, `theme_text_color(ThemeColor)`, `theme_border_fg(ThemeColor)` on `ContainerStyle` — theme-aware colors resolved at `apply()` time
  - `WidgetTheme` — global default colors per widget type, set via `RunConfig::widget_theme()`
  - `theme_fg/theme_bg/theme_border/theme_accent` on `WidgetColors` — semantic color overrides with `resolve_*()` helpers

- **New theme presets**: `Theme::gruvbox_dark()`, `Theme::one_dark()`, `Theme::solarized_light()`

### Tests

- Added 11 new tests (213 → 224 target): Spacing scale, ThemeColor resolve, contrast ratio, new presets, ThemeBuilder spacing, contrast helpers.

## [0.16.1] — 2026-03-24

### Features

- **Treemap widget** — `ui.treemap(&items)` renders a squarified treemap from `&[TreemapItem]`. Auto-filters items too small to display. Labels and values are centered with contrast-aware text color.
- **Half-block heatmap** — `ui.heatmap_halfblock()` uses `▀` with fg/bg color to pack two data rows per terminal row, doubling vertical resolution over `heatmap()`.
- **HD candlestick** — `ui.candlestick_hd()` uses heavy box-drawing `┃` for wicks with proper center alignment, improving readability over the standard `candlestick()`.
- **Stacked bar chart** — `ui.bar_chart_stacked()` / `ui.bar_chart_stacked_with()` stacks bars vertically within each group. Accepts `BarChartConfig` for bar_width, gap, and max_value.
- **`run_static_with`** — static-output mode now accepts `RunConfig` for theme, mouse, and tick rate customization.
- **Expanded demo_infoviz** — 8 tabs (was 4): Overview, Lines, Scatter, Bars, Heatmap, Financial, Treemap, Canvas.

### Improvements

- **`ColorSpan` / `RenderedLine` re-exported** — chart renderer types now accessible from crate root.
- **`virtual_list` visible_height** — changed from `usize` to `u32` for consistency with other size parameters.
- **`sixel_image` parameter names** — unified to `pixel_width`/`pixel_height` (was `pixel_w`/`pixel_h`).
- **Doc examples** — standardized to `no_run` (was mixed `ignore`/`no_run`).
- **Widget count** — crate-level doc updated from "30+" to "50+" reflecting actual widget count.

### Deprecations

- **`bar_chart_styled`** — use `bar_chart_with` instead.

### Safety

- **Scroll feedback assert** — promoted `debug_assert` to `assert` for scroll vector alignment check; prevents silent corruption in release builds.
- **Animation div-by-zero guard** — `Tween`, `Keyframes`, and `Stagger` now return target value immediately when `duration_ticks == 0`.

### Tests

- Added 18 new tests (234 → 252): treemap (5), heatmap_halfblock (3), candlestick_hd (3), bar_chart_stacked (3), bar_chart (1), sparkline (1), heatmap (1), candlestick (1).

## [0.16.0] — 2026-03-23

This release is about consolidation, not API sprawl.
The public grammar stays familiar while the runtime, backend path, and verification story become more disciplined.

### What gets better for users

- **Same easy mental model, stronger core** — the closure-oriented API stays the same, but production run loops, `frame()`, and `TestBackend` now share a single internal frame kernel.
- **Large apps are easier to trust** — interaction allocation, rollback handling, layout collection, and frame/session bookkeeping are more explicit internally instead of relying on scattered implicit coupling.
- **Backend path is more credible** — the `Backend` / `AppState` / `frame()` route now has clearer guarantees, stronger docs, and dedicated contract coverage.

### Backend and runtime hardening

- **Single frame kernel** — production and test rendering now share the same internal frame kernel, reducing lifecycle drift between `frame()`, run loops, and `TestBackend`.
- **Session state split** — internal frame/session data is now grouped into explicit focus, layout-feedback, and diagnostics state instead of one broad bucket.
- **Structured rollback** — `Context` rollback state is restored through a dedicated structured checkpoint instead of manual snapshot field syncing.
- **Real `context` modules** — the old `include!`-based aggregation was replaced with actual Rust modules and narrower `pub(crate)` boundaries.
- **Layout kernel split** — the former `layout.rs` monolith is now separated into command, tree, and collect kernels with `collect_all()` as the sole runtime collector.
- **Interaction allocator unification** — widget interaction slot allocation now flows through shared helpers instead of scattered direct counter mutation.
- **Terminal session hardening** — terminal session setup and teardown are now centralized instead of being split across duplicated fullscreen and inline paths.
- **Terminal flush dedup** — fullscreen and inline terminals share the same internal diff, raw-sequence, and cursor writer path.
- **Interactive widget helpers** — core widgets now prefer shared input and hit-test helpers such as `begin_widget_interaction()`, `available_key_presses()`, and `consume_indices()`.

### Testing and verification

- **Backend contract coverage** — added direct `frame()` / `Backend` contract tests for flush-error propagation, quit semantics, `AppState` persistence, and resize handling.
- **Kernel parity coverage** — added dedicated parity tests that compare `TestBackend` with a custom `frame()` backend across stateful hook frames and previous-frame hit testing.
- **Kernel proptest coverage** — added event-sequence property tests to lock parity between the shared frame kernel and headless test rendering.
- **Persistent `TestBackend` session state** — headless tests now retain full internal frame state across renders, allowing multi-frame focus and hit-map regression coverage instead of hook-only persistence.

### Documentation

- **README sharpened** — the landing page now explains the small grammar, where SLT fits well, where it does not, and why the runtime can be trusted.
- **Backend and testing guides expanded** — low-level guarantees, contract testing, and verification strategy are now documented directly instead of being left implicit in the codebase.
- **Patterns guide upgraded** — large-app organization, helper extraction, and readability practices are now first-class documentation topics.

### Migration notes

- **No planned public breaking change for typical apps** — most users should not need to rewrite application code.
- **Custom backend users get stronger guarantees, not a new abstraction** — the `Backend` trait remains intentionally small.
- **Performance note** — the current 0.16 baseline shows a few small micro-benchmark regressions in core buffer/layout paths and a small win in list rendering; correctness and runtime stability were prioritized first.
- **Pixel mouse / smooth scrolling status** — terminal-side SGR pixel mouse mode and smooth sub-cell scrolling are still deferred beyond 0.16; browser-side pixel mouse remains available in the WASM path.

## [0.15.8] — 2026-03-22

### Documentation

- **Complete docs overhaul** — added 7 new guides: `ANIMATION.md`, `THEMING.md`, `BACKENDS.md`, `TESTING.md`, `DEBUGGING.md`, `FEATURES.md`, `AI_GUIDE.md`.
- **WIDGETS.md rewritten** — now a complete API catalog of every widget, state type, ContainerBuilder method, and CanvasContext primitive.
- **PATTERNS.md expanded** — added animation patterns, responsive layout patterns; removed single-API-usage sections that belong in WIDGETS.md.
- **Translation sync** — Korean, Chinese, Japanese, and Spanish READMEs aligned with the current English structure including all new guide links.
- **Cross-reference cleanup** — README.md, docs/README.md, CONTRIBUTING.md, ARCHITECTURE.md, and DESIGN_PRINCIPLES.md now link to all guides consistently.
- **Stale data fixed** — SECURITY.md version updated to 0.15.x, DESIGN_PRINCIPLES.md version range updated, EXAMPLES.md now shows feature flag requirements.

### Fixes

- **Buffer bounds safety** — `Buffer::get()` and `get_mut()` upgraded from `debug_assert!` to `assert!`, enforcing bounds checks in release builds. Selection overlay now guards against out-of-bounds widget rects.
- **F12 debug toggle missing in async** — `run_async_loop` was the only run loop without F12 support; now fixed via shared `poll_events()`.
- **Syntax highlighting graceful degradation** — tree-sitter config failures now return `None` instead of panicking, allowing fallback to keyword highlighting.

### Performance

- **Events clone eliminated** — internal run loops now transfer event ownership via `std::mem::take` instead of cloning the events vector every frame.

### Internal

- **Run loop dedup** — extracted `poll_events()` shared function, reducing ~160 lines of duplicated event polling across 4 run loops to a single implementation.
- **Saturating u16 casts** — all `u32` to `u16` coordinate casts in `terminal.rs` now use a saturating helper instead of raw `as u16` truncation.
- **CLAUDE.md architecture tree** — updated to reflect current module split with accurate line counts.

## [0.15.7] — 2026-03-22

### Improvements

- **Documentation layering** — root `README.md` is now a landing page focused on the product hook, quick start, example highlights, and the next docs to read instead of acting as the full widget catalog.
- **Guided docs** — added `docs/QUICK_START.md`, `docs/WIDGETS.md`, `docs/PATTERNS.md`, and `docs/EXAMPLES.md` to separate onboarding, API discovery, composition patterns, and runnable example navigation.
- **Contributor navigation** — `CONTRIBUTING.md`, `docs/ARCHITECTURE.md`, and `docs/DESIGN_PRINCIPLES.md` now cross-link the new guides so contributors can move between product-facing and codebase-facing documentation without guessing.
- **Docs consistency** — translated README variants now avoid stale widget counts, align dependency wording with the feature-flagged architecture, and replace deprecated `ui.text_wrap(...)` examples with `ui.text(...).wrap()`.

### Cleanup

- **Duplicate local copies removed** — orphaned `* 2.rs` files under `src/layout/` and `examples/` are removed from the release prep branch to reduce contributor confusion.

## [0.15.6] — 2026-03-21

### Improvements

- **Hot-path render cleanup** — text input and textarea cursor placement now tracks the cursor during rendering instead of scanning the full terminal buffer during flush.
- **Inline flush path** — `InlineTerminal` now emits diffs with direct buffer iteration, removing the per-frame `Vec` allocation previously used by `Buffer::diff()`.
- **Layout build path** — `build_tree()` now consumes the command list and moves owned strings/segments into `LayoutNode`s instead of cloning them through the hot path.
- **Wrapped text reuse** — wrapped text measurements now cache by width so repeated layout sizing and render passes can reuse the same wrapped output within a frame.
- **`perf_regression` example** — new headless perf sanity example covering input cursor rendering, wrapped text, and textarea cursor behavior.

## [0.15.5] — 2026-03-21

### Features

- **Kitty image ID management** — images are uploaded once with `a=t,i=ID` and placed with `a=p`. Identical images (by content hash) are never re-uploaded. Unused images are automatically cleaned up from terminal memory.
- **Kitty zlib compression** — new `kitty-compress` feature flag (included in `full`). Image data is compressed with zlib (`o=z`) before base64 encoding, reducing upload size 2–5×.
- **Kitty scroll crop** — images inside `scrollable()` containers are cropped to the visible viewport using Kitty's `y=` and `h=` source rect parameters. Partially visible images render correctly instead of overlapping.
- **Cell pixel size detection** — `kitty_image_fit()` now queries the terminal's actual cell dimensions via CSI 16 t for accurate aspect ratio calculation. Falls back to 8×16 if detection fails.
- **`demo_kitty_image`** — new example: scrollable gallery of 10 generated images demonstrating viewport culling, scroll crop, and image ID reuse.

### Fixes

- **Viewport culling for images** — `collect_raw_draw_rects` uses signed math for Y calculation and tracks scrollable viewport bounds. Images fully outside the viewport are culled entirely (zero I/O cost).
- **`raw_sequence()` respects clip stack** — sixel and other passthrough sequences are now skipped when outside the current clip region, fixing sixel images inside scrollable containers.
- **Kitty image cleanup on exit** — `Terminal::drop` sends `a=d,d=A` to delete all images before leaving the alternate screen.
- **Individual image deletion** — replaced `d=A` (delete all) with `d=i` (delete by ID) for targeted cleanup. Only changed images are re-uploaded.

### Dependencies

- **`flate2`** — optional dependency for zlib compression (behind `kitty-compress` feature).

## [0.15.4] — 2026-03-20

### Features

- **Table cell inline formatting** — `**bold**`, `*italic*`, `` `code` ``, and `[links](url)` in table cells are now rendered with proper styling instead of plain text.
- **List item link/image support** — `- [text](url)` in markdown now renders clickable links, not raw syntax.
- **`line_wrap()` preserves links** — `Command::Link` is no longer dropped; lines with inline links wrap correctly at container boundaries.

### Fixes

- **Image display consistency** — `![alt](url)` renders as alt text only (code styled), matching `md_strip()` output for correct table column alignment.

### Deprecations

- **`text_wrap()`** — use `ui.text("...").wrap()` chaining instead. `text_wrap()` is still available but marked `#[deprecated]`.

### Demo

- **Complex markdown cases** section: wrapping + links, blockquotes, tables with formatting, mixed content.

## [0.15.3] — 2026-03-20

### Fixes

- **Markdown text wrapping** — paragraph text in `ui.markdown()` now auto-wraps to container width using `text_wrap()`/`line_wrap()` instead of overflowing.
- **Markdown links in wrapped text** — `line_wrap()` was silently dropping `Command::Link`; mixed content with links now uses `line()` to preserve clickable links.
- **Table cell width with markdown** — cells containing `**bold**`, `*italic*`, `[links](url)` now calculate column width from display text, not raw markdown source. Prevents column blowup from long URLs.
- **CI commit style check removed** — redundant with squash merge workflow.

### Features

- **Blockquote rendering** — `> text` in `ui.markdown()` renders with `│ ` left bar and italic dim styling.

## [0.15.2] — 2026-03-20

### Features

- **Programmatic focus control** — `ui.focus_index()`, `ui.set_focus_index(n)`, `ui.focus_count()` for keyboard focus management in complex UIs with multiple focusable widgets.
- **Markdown pipe table rendering** — `ui.markdown()` now renders GFM-style pipe tables (`| A | B |`) with box-drawing borders and bold headers.
- **Markdown link support** — `[text](url)` in `ui.markdown()` renders as clickable OSC 8 links via `ui.link()`. `![alt](url)` renders as `[Image: alt]` placeholder.
- **text_input auto-fill** — `text_input()` now uses `grow(1)` internally, filling available width in row layouts without manual container wrapping.
- **Sixel image docs** — `sixel_image()` docstring expanded with usage example and `SLT_FORCE_SIXEL` documentation (API was already public since v0.14.0).

### Performance

- **Image flush optimization** — `raw_sequences` (Kitty/Sixel image data) are now diff-compared between frames. Static images skip the delete + re-upload cycle entirely, reducing per-frame cost to zero for unchanged images.

### Demo

- **`v0.15.2` tab** in the demo showcasing markdown tables, links, focus control, and text_input grow.

## [0.15.1] — 2026-03-20

### Fixes

- **Tab/BackTab/Esc/F-keys now reachable via `key_code()` / `key_mod()`** — `process_focus_keys()` moved after user closure so user code sees events before the focus system consumes them. Focus cycling still works identically for apps that don't intercept Tab.
- **`process_focus_keys()` respects consumed events** — if user calls `consume_key_code(KeyCode::Tab)`, the focus system no longer cycles on that event.

### Features

- **`raw_key_code(code)` / `raw_key_mod(c, mods)`** — global shortcut helpers that bypass the modal/overlay guard. Use for Esc-to-close, Ctrl+Q-to-quit, and other shortcuts that must work regardless of overlay state.

### Demo

- **`demo_key_test`** — interactive key event tester with mode switching, kitty keyboard toggle, and event log.

## [0.15.0] — 2026-03-19

### Breaking Changes

- **`#[non_exhaustive]` on all extensible enums and structs** — 22 enums (`Event`, `KeyCode`, `KeyEventKind`, `MouseKind`, `MouseButton`, `Color`, `ColorDepth`, `Border`, `Breakpoint`, `Align`, `Justify`, `Direction`, `BarDirection`, `AlertLevel`, `Trend`, `ButtonVariant`, `ApprovalAction`, `LoopMode`, `Marker`, `GraphType`, `LegendPosition`, `ColorScheme`) + 3 structs (`RunConfig`, `KeyEvent`, `MouseEvent`). Existing exhaustive `match` statements must add `_ =>` arm. Struct literal construction from external crates must use builder/constructor.
- **`RunConfig` is now `#[non_exhaustive]`** — use `RunConfig::default().mouse(true).theme(Theme::dark())` builder pattern instead of struct literal

### Features

- **9 new `KeyCode` variants** — `Insert`, `Null`, `CapsLock`, `ScrollLock`, `NumLock`, `PrintScreen`, `Pause`, `Menu`, `KeypadBegin`. Previously silently dropped by the crossterm conversion.
- **3 new `KeyModifiers`** — `SUPER` (Cmd/Win), `HYPER`, `META`. Enables capturing Cmd+S, Win+key combos with Kitty keyboard protocol.
- **`MouseKind::ScrollLeft` / `ScrollRight`** — horizontal scroll events
- **`MouseEvent::pixel_x` / `pixel_y`** — optional pixel-level coordinates. WASM populates from browser; `None` for crossterm
- **`MouseEvent::new()`** — constructor for `#[non_exhaustive]` struct
- **`MouseEvent::is_scroll()`** — check if event is any scroll variant
- **`RunConfig` builder methods** — `.mouse()`, `.kitty_keyboard()`, `.theme()`, `.tick_rate()`, `.color_depth()`, `.max_fps()`, `.scroll_speed()`, `.title()`
- **`RunConfig::scroll_speed`** — configure scroll lines per event at startup
- **`RunConfig::title`** — set terminal window title via OSC 2
- **`Context::set_scroll_speed(n)` / `scroll_speed()`** — runtime scroll speed
- **`Context::scroll_left()` / `scroll_right()`** — horizontal scroll query methods
- **`Event::scroll_up(x, y)` / `scroll_down(x, y)` / `key_release(c)`** — new constructors
- **`Event::is_key()` / `is_mouse()`** — type check helpers
- **`KeyEvent::is_char(c)` / `is_ctrl_char(c)` / `is_code(code)`** — pattern matching helpers
- **`KeyEvent` re-exported** from `slt::KeyEvent` (was missing)

### Notes

- This is a **semver-breaking** release (0.14 → 0.15) due to `#[non_exhaustive]` additions
- Compositing/z-order (overlay, modal) was already fully implemented — no changes needed
- Pixel mouse SGR pixel mode and smooth sub-pixel scrolling deferred to v0.16 pending crossterm upstream support and layout engine refactor
- WASM backend now populates `pixel_x`/`pixel_y` from `event.offset_x()`/`event.offset_y()` — first TUI framework with pixel mouse in browser

## [0.14.2] — 2026-03-19

### Improvements

- **100% doc coverage** — all 101 previously undocumented pub items now have `///` doc comments
- **`#![warn(missing_docs)]`** enabled crate-wide — future pub items without docs produce compiler warnings
- **Event safe accessors** — `Event::as_key()`, `Event::as_mouse()`, `Event::as_resize()`, `Event::as_paste()` return `Option` instead of panicking

### Fixes

- **cfg-gate cleanup** — 9 dead-code warnings when building with `--no-default-features` eliminated. `PANIC_HOOK_ONCE`, `update_last_mouse_pos`, `clear_frame_layout_cache`, `sleep_for_fps_cap` now properly gated behind `crossterm` feature. `sixel_image()` split into crossterm/non-crossterm variants.

## [0.14.1] — 2026-03-19

### Features

- **Tree-sitter syntax highlighting** — `syntax` feature enables AST-accurate code highlighting via `tree-sitter-highlight`. Supports 15 languages: Rust, Python, JavaScript, TypeScript/TSX, Go, Bash, JSON, TOML, C, C++, Java, Ruby, CSS, HTML, YAML. Per-language features available (`syntax-rust`, `syntax-python`, etc.)
- **`code_block_lang(code, lang)`** — new API renders code blocks with language-aware tree-sitter highlighting (falls back to keyword highlighter when `syntax` feature is off or language is unknown)
- **`code_block_numbered_lang(code, lang)`** — numbered variant with same tree-sitter integration
- **`highlight_code(code, lang, theme)`** — public API in `slt::syntax` returns styled segments for custom rendering
- **`is_language_supported(lang)`** — query whether tree-sitter highlighting is available for a language

### Improvements

- **`streaming_markdown()`** code blocks now use per-token keyword highlighting instead of single-color rendering
- **`markdown()`** fenced code blocks now properly track open/close state and render with syntax highlighting (tree-sitter when available, keyword fallback otherwise). Previously, code blocks were rendered as a single `┌─code─` border with no content handling.

### New Dependencies (all optional)

- `tree-sitter-highlight` 0.26 (behind `syntax-*` features)
- 15 grammar crates: `tree-sitter-rust`, `tree-sitter-python`, `tree-sitter-javascript`, `tree-sitter-typescript`, `tree-sitter-go`, `tree-sitter-bash`, `tree-sitter-json`, `tree-sitter-toml-ng`, `tree-sitter-c`, `tree-sitter-cpp`, `tree-sitter-java`, `tree-sitter-ruby`, `tree-sitter-css`, `tree-sitter-html`, `tree-sitter-yaml` (each behind their `syntax-*` feature)

### Notes

- `syntax` feature requires Rust 1.84+ (tree-sitter MSRV). Base MSRV unchanged at 1.81.
- `syntax` is NOT included in `full` to avoid C build dependency surprises. Opt in explicitly with `features = ["syntax"]`.
- Existing `code_block()` and `code_block_numbered()` APIs unchanged — no breaking changes.

## [0.14.0] — 2026-03-19

### Breaking Changes

- **crossterm is now optional** — `crossterm` is a default feature. Users with `default-features = false` must add `features = ["crossterm"]` to retain `run()`, `run_with()`, and other terminal I/O functions. `Backend`, `AppState`, `frame()`, all widgets, and Event types remain always available.
- **Workspace structure** — project is now a Cargo workspace with `slt-wasm` companion crate.

### Features

- **Gradient text** — `ui.text("hello").gradient(Color::Red, Color::Blue)` interpolates foreground color per character
- **BigText (ASCII art)** — `ui.big_text("SLT")` renders 8×8 bitmap font as half-block characters (4 terminal rows tall)
- **Timer display** — `ui.timer_display(elapsed)` formats `Duration` as `MM:SS.CC` or `HH:MM:SS.CC`, stateless display-only
- **QR code** — `ui.qr_code("url")` renders QR codes using half-blocks (requires `features = ["qrcode"]`)
- **RichLog** — `ui.rich_log(&mut state)` scrollable log viewer with styled entries, auto-scroll, max_entries trimming
- **DirectoryTree** — `ui.directory_tree(&mut state)` tree widget with folder/file icons, `from_paths()` builder
- **Event constructors** — `Event::key_char('q')`, `Event::key(KeyCode::Enter)`, `Event::resize(80, 24)`, `Event::mouse_click(x, y)`, etc. — create events without crossterm dependency
- **OSC 11 background color query** — `detect_color_scheme()` returns `ColorScheme::Dark`/`Light`/`Unknown` (crossterm-only)
- **OSC 52 clipboard read** — `read_clipboard()` returns clipboard contents via terminal query (crossterm-only)
- **WASM backend** — `slt-wasm` companion crate provides `DomBackend` for browser rendering via `<span>` elements with `requestAnimationFrame` loop

### Architecture

- **crossterm decoupled** — crossterm is now `optional = true` with `default = ["crossterm"]`. Core API (`Backend`, `AppState`, `frame()`, all widgets, Event types) compiles without crossterm. Terminal I/O (`run()` family, `Terminal`, `InlineTerminal`) is `#[cfg(feature = "crossterm")]`
- **Feature flag structure** — `default = ["crossterm"]`, `async = ["dep:tokio", "crossterm"]`, `qrcode = ["dep:qrcode"]`, `full = ["crossterm", "async", "serde", "image", "qrcode"]`

### New Types

- `RichLogState`, `RichLogEntry` — log viewer state
- `DirectoryTreeState` — directory tree state (wraps `TreeState`)
- `ColorScheme` — `Dark`, `Light`, `Unknown` (crossterm-only)

### New Dependencies

- `qrcode` 0.14 (optional, behind `qrcode` feature)
- `wasm-bindgen`, `web-sys`, `js-sys` (slt-wasm crate only)

### Demo

- New "v0.14.0" tab showcasing gradient text, BigText, timer, QR code, RichLog, and DirectoryTree

## [0.13.2] — 2026-03-19

### Features

- **Tooltip** — `ui.tooltip("text")` renders a hover popup for any widget (deferred overlay rendering)
- **Table zebra striping** — `state.zebra = true` for alternating row backgrounds
- **Fuzzy matching** — `command_palette` now scores by character order match, not just substring
- **Calendar widget** — `ui.calendar(&mut CalendarState)` date picker with month navigation and day selection
- **Screens/routing** — `ScreenState` push/pop navigation stack with `ui.screen()` helper
- **Static output** — `slt::run_static()` for CLI tools with scrolling logs above + live TUI below
- **Sixel image** — `ui.sixel_image()` renders images on Sixel-capable terminals (xterm, foot, mlterm)

### Fixes

- **Hit detection architecture** — `hit_areas` now indexed by `interaction_id` (sparse vector) instead of DFS traversal order; fixes mouse hover/click targeting wrong widgets when overlays exist
- **Confirm widget** — add mouse click support for [Yes]/[No] (was keyboard-only)
- **Tooltip rendering** — deferred emit pattern prevents `interaction_count` shifts between main content widgets

### Testing & Infrastructure

- 8 new criterion benchmarks (tabs, checkbox, select, progress, tree, sparkline, grid, calendar)
- 8 new insta snapshot tests for key widget renders
- Demo tab `v0.13.2` added (tab index 13) showcasing all new features

## [0.13.1] — 2026-03-19

### Fixes

- Fix VS16 emoji rendering — explicitly clear trailing cell for characters containing U+FE0F variation selector
- Fix horizontal resize artifacts — clear screen when terminal width shrinks between frames
- Fix modal focus trap — Tab/Shift+Tab now cycles only within modal focusables, preventing focus escape

### Testing

- Add `proptest` property-based testing for layout engine (5 test cases, 500 iterations each)
  - Arbitrary dimensions, extreme grow values, deep nesting, grid layouts, percentage sizing

## [0.13.0] — 2026-03-18

### Breaking Changes

- **`modal()`** now returns `Response` instead of `()` — enables backdrop click detection
- **`overlay()`** now returns `Response` instead of `()` — consistent with other containers
- **`virtual_list()`** now returns `Response` instead of `&mut Self` — consistent with `list()`
- **`command_palette()`** now returns `Response` instead of `Option<usize>` — use `state.last_selected` for the selected index
- **`Response`** now has `#[must_use]` — unused Response values produce compiler warnings

### Features

- Add `Debug` and `Clone` derives to all widget state types (17 types)
  - `FormState` gets `Debug` only (closures prevent `Clone`)
  - `TextInputState` gets manual `Debug`/`Clone` impl (validator closures excluded from clone)
- Add `Debug`/`Clone` to helper types: `ToastMessage`, `ToastLevel`, `TreeNode`, `PaletteCommand`, `FormField`
- Add `CommandPaletteState::last_selected` field for retrieving selected command index

### Performance

- Reduce per-frame string allocations in hot render paths: `format!()` calls 78 → 19 across widget rendering code

### Documentation

- Add doc comments to 28 undocumented public APIs in `widgets.rs` (AlertLevel, FilePickerState, SelectState, etc.)
- Add doc comments to 7 items in `style.rs` (WidgetColors, BorderSides methods)

### Fixes

- Add bounds checking to `Buffer::get()`/`get_mut()` via `debug_assert!` — prevents silent u32 underflow panics
- Add empty cells guard in `streaming_text()` — prevents index-out-of-bounds panic on empty input
- Log errors instead of silently ignoring them in `open_url()` and `copy_to_clipboard()`

### CI/Governance

- Add `typos` job for automatic spell checking
- Add `cargo-hack` job for feature combination verification
- Add `cargo-deny` for license and supply chain security (`deny.toml`)
- Add `committed` for Conventional Commit enforcement on PRs

## [0.12.13] — 2026-03-18

### Fixes

- Fix docs.rs build failure: replace removed `doc_auto_cfg` feature with `doc_cfg` (removed in rustc 1.92.0, merged into `doc_cfg`)

## [0.12.12] — 2026-03-18

### Improvements

- Add `Default` impl for 8 widget state types: `FormField`, `ToastMessage`, `ListState`, `FileEntry`, `TabsState`, `TableState`, `SelectState`, `RadioState`
- Replace ~35 duplicated breakpoint methods on `ContainerBuilder` with `define_breakpoint_methods!` macro
- Split long widget functions into focused helpers: `table()`, `select()`, `bar_chart_styled()`
- Improve `use_memo` panic message with type information and guidance
- Add `PartialEq` derive to `WidgetColors`

### Documentation

- Add doc comments to `ThemeBuilder` (17 methods), `Palette` (16 constants), `ContainerStyle` fields, `WidgetColors` methods, `Modifiers` constants
- Reduce `missing_docs` warnings from 229 to 68
- Update `CLAUDE.md` architecture section (add `widgets_interactive.rs`, update line counts)

### Tests

- Add 49 new unit tests for `style.rs` (24), `style/theme.rs` (11), `widgets.rs` (14)
- Test suite: 52 → 393 total tests

## [0.12.11] — 2026-03-18

### Documentation

- Add `DESIGN_PRINCIPLES.md` — core design philosophy, widget contract, error handling guide, API stability policy
- Add `ARCHITECTURE.md` — module map, frame lifecycle, data flow, visibility rules
- Add `SECURITY.md` — vulnerability reporting policy
- Add PR template with quality checklist
- Add issue templates (bug report, feature request)
- Add `CODEOWNERS`
- Enhance `CONTRIBUTING.md` with widget creation checklist and design principles reference

### Internal

- Add crate-level lints: `forbid(unsafe_code)`, `deny(clippy::unwrap_in_result)`, `warn(clippy::unwrap_used)`, `warn(clippy::dbg_macro)`, `warn(clippy::print_stdout)`, `warn(clippy::print_stderr)`, rustdoc link lints
- Add doc coverage CI check (non-blocking) for `missing_docs` tracking
- Add `doc_auto_cfg` — feature-gated items now display their required feature on docs.rs
- Add `cargo-semver-checks` to CI (informational, non-blocking)
- Reduce crates.io package size (exclude `AUDIT-REPORT.md`, `CLAUDE.md`)

## [0.12.10] — 2026-03-17

### Features

- **`flex_center()`**: ContainerBuilder shorthand for `.justify(Center).align(Center)` — center children on both axes in one call
- **`border_x()` / `border_y()`**: ContainerBuilder shorthands for showing only horizontal (left+right) or vertical (top+bottom) borders
- **`text_center()` / `text_right()`**: Text chain shorthands for `.align(Align::Center)` / `.align(Align::End)` — horizontal text alignment
- **`text_color(Color)`**: ContainerBuilder style inheritance — set a default text color that propagates to all child text elements. Individual `.fg()` calls override.
- **`row_gap()` / `col_gap()`**: ContainerBuilder axis-specific gap control. `row_gap(v)` applies to `.col()` containers, `col_gap(v)` applies to `.row()` containers. `.gap()` still sets both.
- **`align_self(Align)`**: ContainerBuilder per-child cross-axis alignment override, like CSS `align-self`. Each child can independently override the parent's `align()`.
- **`truncate()`**: Text chain method for overflow with ellipsis (`…`). Truncates text to its allocated width when it exceeds the container or `.w()` constraint.
- **`ContainerStyle`**: All 7 new properties available as const methods: `text_color()`, `row_gap()`, `col_gap()`, `align_self()` + composable via `.apply()`
- **`demo.rs`**: New "v0.12.10" tab showcasing all 7 features with interactive examples

## [0.12.9] — 2026-03-17

### Features

- **`border_fg(Color)`**: ContainerBuilder shorthand for border foreground color
- **`separator_colored(Color)`**: Separator with custom color
- **`separator()` chaining**: Now returns `&mut Self` — `.fg()`, `.dim()` etc. chainable
- **`help_colored(bindings, key_color, text_color)`**: Help bar with custom key/text colors

## [0.12.8] — 2026-03-17

### Features

- **`kitty_image_fit(rgba, w, h, cols)`**: Aspect-ratio-preserving image display. Height auto-calculated from image ratio. Terminal handles scaling via Kitty protocol `c`/`r` params — no software resize.
- **`normalize_rgba()`**: RGBA data resilience. Short data is zero-padded, long data truncated. Images never fail silently.
- **`kitty_image()` / `kitty_image_fit()`**: Now return `Response` (was `()`) for API consistency.

### Bug Fixes

- **Jennie image not rendering**: `jpeg_decoder` hardcoded 237px height — now preserves original dimensions per image.
- **Kitty image ghost on tab switch**: Delete all previous images before rendering new frame.

## [0.12.7] — 2026-03-17

### Features

- **`kitty_image_fit()`**: Auto-resize + center-crop images to fill container. Nearest-neighbor scaling, no external dependencies.
- **Kitty image cleanup**: Previous-frame images are deleted before rendering new ones (fixes tab-switch ghost images)
- **demo_wiki**: BLACKPINK wiki-style demo with real namu wiki photos via Kitty protocol

## [0.12.6] — 2026-03-17

### Features

- **Kitty graphics protocol**: `kitty_image()` renders pixel-perfect images via Kitty protocol (Ghostty, Kitty, WezTerm)
- **demo_wiki**: BLACKPINK wiki-style demo with Kitty images and tabbed member profiles

## [0.12.5] — 2026-03-17

### Bug Fixes

- **`candlestick()` container sizing fix**: Switched rendering to `ContainerBuilder::draw()` with layout-provided `Rect`, so chart width/height now match the allocated container area instead of caller-provided dimensions.
- **`candlestick()` API update**: Removed explicit `width`/`height` parameters. New signature is `candlestick(candles, up_color, down_color)`.
- **`button_colored()` layout stability**: Unified label format to `[ label ]` and removed custom-bg-dependent text width/style branching that caused focus/hover layout shifts.
- **`demo_trading` stability**: Migrated to the new `candlestick()` API, added `Esc` quit handling, fixed right column/bottom panel heights, and set `page_size = 5` on all synced tables.

## [0.12.4] — 2026-03-16

### Features

- **`WidgetColors`**: New per-widget color override system. Pass `&WidgetColors` to any `_colored()` variant to override theme colors on individual widgets. Theme remains the default fallback.
  ```rust
  let red = WidgetColors::new().fg(Color::White).bg(Color::Red).accent(Color::LightRed);
  ui.button_colored("Delete", &red);
  ```

- **Per-widget `_colored()` methods**: 10 widgets now support individual color customization:
  - `button_colored()`, `text_input_colored()`, `checkbox_colored()`, `toggle_colored()`
  - `progress_bar_colored()`, `tabs_colored()`, `select_colored()`, `radio_colored()`
  - `list_colored()`, `table_colored()`

- **Text size/margin setters**: Text and link elements now support size constraints and margin via style chaining:
  ```rust
  ui.text("hello").w(20).m(1);
  ui.text("padded").mx(2).min_w(10);
  ```
  New methods: `w()`, `h()`, `min_w()`, `max_w()`, `min_h()`, `max_h()`, `m()`, `mx()`, `my()`, `mt()`, `mr()`, `mb()`, `ml()`

- **Color light variants**: 8 new ANSI bright color variants:
  `DarkGray`, `LightRed`, `LightGreen`, `LightYellow`, `LightBlue`, `LightMagenta`, `LightCyan`, `LightWhite`

## [0.12.3] — 2026-03-16

### Chart Rendering Engine Overhaul

Design principle: **"Chart = content, Container = chrome"** — charts render plot area + data decorations; containers handle borders, padding, and titles. Eliminates the Tailwind-style API conflict where chart frames duplicated container borders.

#### Breaking Default Changes
- **`frame_visible` defaults to `false`**: Charts no longer draw their own `┌─┐`/`└─┘` border frame. Use container `.bordered()` for borders. Opt back in with `c.frame(true)`.
- **Histogram title removed**: `histogram()` no longer renders a hardcoded "Histogram" title row. Use container `.title("Histogram")` instead.

#### Rendering Quality
- **X-axis integrated rendering**: Axis tick line and labels merged into a single row — saves 1 row of overhead per chart. ~33% more plot area for small charts.
- **Smarter tick algorithm for small charts**: Plot heights < 4 rows gracefully degrade to min/max boundary ticks instead of producing broken or missing labels. Heights 4–14 allow denser tick spacing (1 row per interval vs 2).
- **Subtler grid**: Default grid color changed from dim white to `Color::Indexed(238)` — grid dots no longer compete visually with data points.
- **Y-label truncation fix**: Vertical y-axis labels (ylabel) hidden when plot area is too short to render them meaningfully, preventing garbled single-character display.

#### Bar Chart Overhaul (ratatui-inspired)
- **Horizontal sub-cell precision**: Bars now use `▏▎▍▌▋▊▉█` for 8x resolution instead of full `█` blocks. Applies to `bar_chart()`, `bar_chart_styled()`, and `bar_chart_grouped()`.
- **`Bar::text_value()`**: Custom display text per bar (e.g., `Bar::new("Q1", 72.0).text_value("72%")`). Falls back to `format_compact_number()` when unset.
- **`Bar::value_style()`**: Override value label styling per bar.
- **`BarChartConfig` builder**: New `bar_chart_with()` and `bar_chart_grouped_with()` APIs with `bar_width`, `bar_gap`, `group_gap`, `max_value`, and `direction` controls.
- **Wide vertical bars**: `bar_width > 1` renders multi-cell bars. `bar_width >= 3` embeds value text inside the bar with inverted colors (ratatui pattern).

#### Bug Fixes
- **Tab click off-by-one**: `tabs()` widget had `interaction_count` incremented 68 lines after capture (all other widgets increment immediately). Caused `prev_hit_map` to reference the wrong rect, making some tabs unclickable.

#### Demo
- **demo_infoviz tabbed layout**: 4-tab navigation (Overview / Lines / Bars / Advanced). Overview shows all chart types at a glance. Detail tabs give each chart full height (~16 rows plot area vs previous 2-3 rows). Bars tab showcases `bar_chart_with(bar_width=3)`, `bar_chart_grouped_with(group_gap=2)`, and `Bar::text_value()`.

## [0.12.2] — 2026-03-16

### Refactor
- **chart.rs split into 6 modules**: `chart.rs` (533 lines) + `chart/render.rs` (485), `chart/grid.rs` (228), `chart/braille.rs` (184), `chart/bar.rs` (181), `chart/axis.rs` (161). No API or logic changes — pure file reorganization following Rust 2018 module pattern.

## [0.12.1] — 2026-03-16

### Chart System Overhaul — matplotlib-level customization

#### New Chart Types
- **`GraphType::Area`**: Area fill rendering — fills below the line to baseline with braille dots. Use via `c.area(&data)` or `area_chart()` / `area_chart_colored()`.
- **`candlestick(candles, w, h, up_color, down_color)`**: OHLC candlestick chart using `│` (wick) and `█` (body) block characters with automatic Y-axis scaling.
- **`heatmap(data, w, h, low_color, high_color)`**: 2D data grid rendered as colored `█` blocks with RGB color blending.

#### New Chart Customization
- **Manual ticks**: `c.xticks(&[0.0, 5.0, 10.0])`, `c.yticks(&[...])` — override auto-computed tick positions.
- **Tick labels**: `c.xtick_labels(&[0.0, 6.0, 11.0], &["Jan", "Jul", "Dec"])` — custom text labels at tick positions.
- **Reference lines**: `c.axhline(50.0, style)`, `c.axvline(5.0, style)` — horizontal/vertical reference lines with custom styling.
- **Direction coloring**: `c.line(&data).color_by_direction(green, red)` — per-segment up/down coloring for price charts.
- **Style overrides**: `c.title_style(style)`, `c.grid_style(style)`, `c.x_axis_style(style)`, `c.y_axis_style(style)`.
- **Visibility toggles**: `c.frame(false)`, `c.x_axis_visible(false)`, `c.y_axis_visible(false)` — hide frame, axes independently.

#### New Convenience Methods
- **`line_chart_colored(data, w, h, color)`**: Line chart with custom color (vs theme.primary).
- **`area_chart(data, w, h)`**: Filled area chart with theme color.
- **`area_chart_colored(data, w, h, color)`**: Filled area chart with custom color.

### New Types
- **`Candle`**: `{ open, high, low, close }` for candlestick data.

## [0.12.0] — 2026-03-16

### Features
- **Custom Backend API**: `pub trait Backend { size, buffer_mut, flush }` — implement custom rendering targets (WebGL, egui, SSH, test harnesses). Pair with `AppState` and `slt::frame()` to drive the render loop from external event loops.
- **`streaming_markdown()`**: New widget combining streaming text with markdown rendering — headings, bold, italic, inline code, bullet lists, code blocks with blinking cursor during streaming.

### Bug Fixes
- **`confirm()` hook panic on tab switch**: Removed internal `use_state()` from `confirm()` widget — was the only widget using internal hooks, causing panic when conditionally rendered across tab switches. Now uses the `result: &mut bool` parameter directly for selection state.

### Improvements
- **`parse_inline_segments()` visibility**: Changed from private to `pub(crate)` — enables inline markdown formatting reuse across widget modules.
- **README architecture section**: Added Custom Backends guide with code example and AI-Native Widgets table.

## [0.11.0] — 2026-03-16

### BREAKING: Response Pattern
- **All widgets return `Response`**: `button()`, `checkbox()`, `toggle()`, `list()`, `table()`, `tabs()`, `select()`, `radio()`, `multi_select()`, `text_input()`, `textarea()`, `accordion()`, `alert()`, `tool_approval()`, and all display/viz widgets now return `Response { clicked, hovered, changed, focused, rect }` instead of `bool`, `&mut Self`, or `()`.
- **Migration**: `if ui.button("x") {` → `if ui.button("x").clicked {`; `ui.checkbox("x", &mut v);` → check `.changed` field.
- `text()`, `styled()`, `link()` are unchanged — they still return the text builder for `.bold().fg()` chaining.
- `command_palette()` is unchanged — still returns `Option<usize>`.

### New Widgets
- **`slider("label", &mut value, range)`**: Horizontal slider for numeric input. Left/Right/h/l to adjust, returns `Response` with `.changed`.
- **`confirm("question?", &mut bool)`**: Yes/No button pair. y/n shortcuts, Tab to switch focus. Returns `Response` with `.clicked` when answered.
- **`file_picker(&mut FilePickerState)`**: Directory browser with Enter to navigate, Backspace to go up, extension filter, hidden file toggle.
- **`notify("message", ToastLevel)`**: App-level toast notification — no external `ToastState` needed. Auto-dismisses after ~3 seconds.
- **`help_from_keymap(&KeyMap)`**: Renders help bar automatically from a `KeyMap` struct.

### New Types
- **`KeyMap`** + **`Binding`**: Declarative key binding management with builder pattern. `.bind('q', "quit")`, `.bind_code(KeyCode::Up, "up")`, `.bind_mod('s', KeyModifiers::CONTROL, "save")`, `.bind_hidden(...)`.
- **`FilePickerState`** + **`FileEntry`**: State for the file picker widget.
- **`Palette`**: Color palette struct with 11 shades (c50–c950).
- **`palette::tailwind`**: 22 Tailwind CSS color palettes (slate through rose) as `const` values. Usage: `slt::palette::tailwind::BLUE.c500`.

### New Features
- **`TextInputState::set_suggestions()`**: Autocomplete dropdown with prefix matching. Tab accepts, Up/Down navigates, Esc closes.
- **`TextInputState::add_validator()`**: Multiple validators with multi-error collection. `.errors()` returns all validation errors.
- **`Context::light_dark(light, dark)`**: Returns the appropriate color based on current theme's dark/light mode.
- **`ListState::set_items()`**: Safe item replacement with automatic view index rebuild.
- **`Rect` helpers**: `.centered(w,h)`, `.union()`, `.intersection()`, `.contains(x,y)`, `.rows()`, `.positions()`.

### Bug Fixes
- **`use_memo` panic messages**: Now include hook index and expected type name (matching `use_state` quality).
- **InlineTerminal background**: `flush()` now respects `theme_bg` via `reset_with_bg()`.
- **`Color::blend()` rounding**: Changed truncation (`as u8`) to rounding (`.round() as u8`). `blend(White, Black, 0.5)` now correctly returns `(128,128,128)`.
- **README signature fixes**: `stat()`, `key_hint()`, `code_block()`, `accordion()` examples corrected.
- **ListState direct mutation crash**: `pkg_list.items = items` without rebuild caused stale view indices. Fixed with `set_items()`.

### Improvements
- **Re-exports**: Easing functions (`ease_in_quad`, `ease_out_bounce`, etc.), `ContainerBuilder`, `Cell`, `Direction`, `Palette` now exported from crate root.
- **Default impls**: `ListState`, `TabsState`, `TableState`, `SelectState`, `RadioState`, `MultiSelectState`, `TreeState`, `CommandPaletteState`, `ToolApprovalState` all implement `Default`.
- **Refactoring**: `table()` (229→3 helpers), `select()` (138→2 helpers), `bar_chart_styled()` (228→2 helpers) split into smaller functions. Vertical nav pattern extracted into shared `handle_vertical_nav()` from 7 widgets.

### Demo
- Consolidated 19 → 14 examples. Removed debug tools (`test_mouse`, `debug_selection`). Absorbed `demo_table` and `demo_ime` into main demo.
- New "v0.11.0" tab in `demo.rs` showcasing all new features.
- All help bars now correctly show `Ctrl+Q` / `Ctrl+T` modifiers.

## [0.10.1] — 2026-03-16

### Performance
- **Cell.symbol**: `String` → `CompactString` — eliminates heap allocation for ≤24-byte symbols (99%+ of terminal cells). Same approach as ratatui.
- **Cell.hyperlink**: `Option<String>` → `Option<CompactString>` — reduces per-cell overhead for hyperlinks.
- **diff+flush inline**: Removed intermediate `Vec<(u32, u32, &Cell)>` allocation in `Terminal::flush()`. Now diffs and writes to stdout in a single pass.
- **reset_with_bg()**: Theme background applied during buffer reset instead of a separate O(w×h) loop per frame.

### Changes
- **MSRV**: 1.74 → 1.81 (required by `compact_str` 0.9)
- **New dependency**: `compact_str` 0.9 (no-default-features) — adds 4 small transitive deps (castaway, ryu, static_assertions, rustversion)

## [0.10.0] — 2026-03-15

### Bug Fixes
- **error_boundary terminal recovery**: panic hook fires before `catch_unwind`, destroying terminal state. Now re-enters raw mode + alternate screen after catching the panic.
- **error_boundary rollback scope**: previously only restored 2 fields (`commands`, `last_text_idx`). Now captures and restores all 13 mutable per-frame fields via `ContextSnapshot` — prevents focus/hook/modal/group state corruption after caught panics.
- **`Theme::light()` dark_mode**: `dark_mode` was hardcoded to `true` regardless of theme. Now reads `theme.is_dark`.

### New API
- **`consume_key(c)` / `consume_key_code(code)`**: explicitly consume a key event, preventing widgets from handling it. Unlike `key()`/`key_code()` which peek without consuming.

### Theme
- **`Theme.is_dark`**: new `pub is_dark: bool` field on `Theme`. All 7 built-in presets set it correctly. `ThemeBuilder` supports `.is_dark(bool)`.
- **`Theme::light()` redesign**: Tailwind slate-based high-contrast palette — `Rgb(15,23,42)` text on `Rgb(248,250,252)` background, blue-600 primary, proper contrast for success/warning/error.
- **Default text color**: `ui.text()` now defaults fg to `theme.text` instead of terminal default. Ensures readability in light mode.
- **Root background fill**: screen background filled with `theme.bg` when not `Color::Reset`.

### DX
- **`#[must_use]` message**: `ContainerBuilder` warning now says "does nothing until .col(), .row(), .line(), or .draw() is called"
- **Documentation fixes**: RunConfig docs corrected from 100ms to 16ms (60fps), README `docs.rs/slt` → `docs.rs/superlighttui`, border style count 4 → 6, removed dead `demo_v050` reference.
- **Clippy clean**: `cargo clippy --all-targets --all-features -- -D warnings` now passes (fixed `collapsible_if`, `field_reassign_with_default`, `saturating_sub`, `if_same_then_else`, `too_many_arguments`, `len_zero`).

### Demo
- Theme-aware colors: hardcoded `Color::Green`/`Color::Red`/`Color::Cyan` replaced with `theme.success`/`theme.error`/`theme.primary` for proper light/dark mode rendering.

## [0.9.5] — 2026-03-15

### Tests
- 15 new widget tests: divider_text, alert (render + dismiss), breadcrumb, accordion (open/closed), badge (render + colored bg), key_hint (reversed), stat (render + trend arrow), definition_list, empty_state, code_block (render + numbered)

### Improvements
- **code_block theme auto-switch**: syntax highlighting adapts to dark/light theme — dark uses One Dark palette, light uses One Light
- **Syntax highlighting multi-language**: keywords for Python, JavaScript, Go added alongside Rust
- **breadcrumb Outline style**: segments use `ButtonVariant::Outline` for cleaner navigation look
- **widgets_viz.rs split**: 3012 → 884 lines. Interactive widgets (list, table, tabs, button, etc.) extracted to `widgets_interactive.rs` (2132 lines)
- **demo_dashboard upgraded**: uses `divider_text`, `stat_trend`, `stat_colored`, `badge_colored`

### Documentation
- README.md updated with v0.9.0-v0.9.4 features
- SLT skill updated with new widget API docs

## [0.9.4] — 2026-03-15

### Features — 10 New Widgets

**Tier 1 (not composable from primitives):**
- **`divider_text(label)`**: horizontal rule with centered text label — `──── Settings ────`
- **`alert(message, AlertLevel)`**: persistent inline notification with icon + dismiss — returns `true` when dismissed
- **`breadcrumb(&["Home", "Settings"])`**: clickable path navigation — returns `Some(idx)` on segment click
- **`accordion(title, &mut open, |ui| { ... })`**: collapsible content section with ▾/▸ toggle

**Tier 2 (convenience widgets):**
- **`badge(label)` / `badge_colored(label, color)`**: inline colored tag with auto-contrast foreground
- **`key_hint(key)`**: inline keyboard shortcut display — `[Ctrl+S]` reversed style
- **`stat(label, value)` / `stat_colored` / `stat_trend`**: dashboard metric with optional trend arrow ↑↓
- **`definition_list(&[("key", "value")])`**: auto-aligned key-value pairs
- **`empty_state(title, desc)` / `empty_state_action`**: centered placeholder for empty lists
- **`code_block(code)` / `code_block_numbered`**: bordered code display with optional line numbers

### New Types
- `AlertLevel` enum: `Info`, `Success`, `Warning`, `Error`
- `Trend` enum: `Up`, `Down`

## [0.9.3] — 2026-03-15

### Refactoring
- **Run loop deduplication**: extracted `run_frame()` generic over `TerminalBackend` trait — 3 near-identical ~300-line loops replaced with 1 shared frame function + 3 thin wrappers. `lib.rs` reduced from 940 to 732 lines
- **FrameState struct**: bundled 15+ per-frame local variables into `FrameState`, eliminating `Context::new()` 17-parameter constructor and removing `#[allow(clippy::too_many_arguments)]`
- **TerminalBackend trait**: `Terminal` and `InlineTerminal` now implement a shared trait with `size()`, `buffer_mut()`, `flush()`, `handle_resize()`
- **style.rs split**: extracted `style/color.rs` (Color enum + ColorDepth, 316 lines) and `style/theme.rs` (Theme + ThemeBuilder, 353 lines). `style.rs` reduced from 1429 to 765 lines
- **ContainerBuilder field unification**: renamed `bg_color` → `bg`, `dark_bg_color` → `dark_bg` to match `ContainerStyle` field names

## [0.9.2] — 2026-03-15

### Features
- **`gap_at(bp, value)`**: unified breakpoint API — `ui.container().gap_at(Md, 2)` replaces `ui.container().md_gap(2)`. Added 7 `_at` methods: `gap_at`, `w_at`, `h_at`, `min_w_at`, `max_w_at`, `grow_at`, `p_at`. Existing methods kept for backward compatibility

### Performance
- **String clone elimination**: `ContainerBuilder::finish()` changed to `mut self`, replacing `group_name.clone()` with `group_name.take()` — eliminates one heap allocation per container per frame

### Refactoring
- **context.rs split** (6527 → 2163 lines): widget methods extracted to `context/widgets_display.rs` (896), `context/widgets_input.rs` (540), `context/widgets_viz.rs` (3012)
- **layout.rs split** (2294 → 1411 lines): flexbox algorithm extracted to `layout/flexbox.rs` (343), rendering to `layout/render.rs` (548)
- **terminal.rs split** (1044 → 880 lines): selection logic extracted to `terminal/selection.rs` (175)

## [0.9.1] — 2026-03-15

### Bug Fixes
- **draw_raw focus_id**: `pending_focus_id.take()` was called twice in `RawDraw` node creation — second call clobbered the first with `None`, breaking `FocusMarker` on draw_raw regions

### Improvements
- **Hook panic messages**: `use_state` type mismatch now reports hook index and expected type name (`use_state type mismatch at hook index 3 — expected i32`) instead of bare `"use_state type mismatch"`
- **draw_raw docs**: added `'static` bound explanation with workaround code example to `ContainerBuilder::draw()` rustdoc

### Tests
- 7 new draw_raw tests: `draw_raw_with_grow_fills_available_width`, `draw_raw_alongside_normal_widgets`, `draw_raw_with_fixed_size`, `draw_raw_styled_content`, `draw_raw_multiple_regions`, `collect_all_focus_rects_match_tab_navigation`, `collect_all_scroll_works_after_merge`

## [0.9.0] — 2026-03-15

### Features
- **`draw_raw()`**: direct buffer access via `ContainerBuilder::draw()` — write to `&mut Buffer` with computed `Rect` after layout. Clip protection prevents writes outside allocated area. Enables custom renderers, game-like effects, and protocol visualizers without the Command pipeline overhead
- **`Buffer` and `Rect` re-exported**: `slt::Buffer` and `slt::Rect` now available at crate root for `draw_raw()` users

### Performance
- **7× fewer tree traversals per frame**: merged 7 independent `collect_*` functions into a single `collect_all()` DFS pass returning a `FrameData` struct — 1000-node trees go from 7000 to 1000 node visits per frame
- **Keyframes: zero allocations per frame**: `Keyframes::value()` no longer clones+sorts the stop list every frame — stops are sorted once at construction time via `stop()` builder
- **Delta-based style flushing**: `terminal::flush()` now emits only changed attributes (fg/bg/modifiers) instead of full `ResetColor + SetAttribute(Reset) + apply_style()` on every style transition — reduces escape sequences by ~50% for typical UIs

### Internal
- Removed 204 lines of dead `collect_*` code after merge
- Added `FrameData` struct and `collect_all()` to layout.rs
- Added `RawDrawCallback` type alias for deferred draw closures
- 3 new tests: `draw_raw_renders_to_buffer`, `draw_raw_respects_constraints`, `draw_raw_clips_outside_rect`
- New example: `demo_raw_draw` showcasing gradient, plasma, and box drawing effects

## [0.8.4] — 2026-03-15

### Bug Fixes
- **Tabs empty labels crash**: guard modulo-by-zero when `TabsState::new(vec![])` — no longer panics
- **Sparkline div-by-zero**: already guarded (verified, no change needed)

### Improvements
- **`State<T>`**: now `Copy + Clone + Debug + PartialEq + Eq` — pass by value, no `&` needed
- **`ContainerStyle`**: now `Copy` — eliminates unnecessary `.clone()` calls
- **`ContainerStyle`**: added `min_h()`, `max_h()`, `w_pct()`, `h_pct()` builder methods
- **`full` feature flag**: `features = ["full"]` enables async + serde + image
- **docs.rs metadata**: `all-features = true` — async/serde/image APIs now visible on docs.rs

## [0.8.3] — 2026-03-15

### Features
- **ContainerStyle**: reusable composable style recipes — `const CARD: ContainerStyle = ContainerStyle::new().border(Border::Rounded).p(1)` + `ui.container().apply(&CARD)`
- **Rustdoc examples**: added `/// # Example` sections to `modal`, `group`, `use_state`, `use_memo`, `apply`

### Bug Fixes
- **Markdown Korean panic**: `parse_inline_segments` used byte indices on char-indexed positions — panicked on multi-byte CJK text (`**bold**` with Korean). Now uses char-based string operations
- **Example warnings**: removed unused variables and dead code in demo, demo_cli

## [0.8.2] — 2026-03-15

### Features
- **IME cursor always visible**: text_input/textarea cursor no longer blinks — always shown when focused, enabling OS IME popup to anchor correctly for Korean/CJK input
- **text_input horizontal scroll**: long text scrolls within container bounds instead of overflowing — CJK double-width aware via unicode-width

### Added
- `demo_ime.rs` example for Korean/CJK input testing

## [0.8.1] — 2026-03-15

### Bug Fixes
- **ListState filter rendering**: `list()` now renders only filtered items via `view_indices` — previously `set_filter()` updated indices but rendering ignored them
- **ThemeBuilder export**: `ThemeBuilder` now exported from `slt::ThemeBuilder` — was inaccessible in v0.8.0

### Removed
- **Pie chart**: `pie_chart()` removed — not practical for terminal display
- **Area chart**: `GraphType::Area` and `ChartBuilder::area()` removed

### Improvements
- Add rustdoc to group hover/focus public API methods
- Demo: add group hover and use_memo sections to v0.8.0 tab
- Demo: interactive theme builder with Coral/Ocean/Forest presets
- Demo: all keyboard shortcuts changed to Ctrl+key to prevent input conflicts
- Other demos (spreadsheet, dashboard, cli): same Ctrl+key migration

## [0.8.0] — 2026-03-14

### Features
- **Hooks**: `use_state()` / `use_memo()` — React-style persistent state with `State<T>` handle pattern
- **Dark mode prefix**: `dark_bg()`, `dark_border_style()` — conditional container styles for dark/light modes
- **Responsive variants**: `xs_w()` through `xl_w()`, `_h`, `_min_w`, `_max_w`, `_gap`, `_p`, `_grow` (35 methods) — breakpoint-conditional layout
- **Group hover/focus**: `ui.group("card").col(...)` with `group_hover_bg()` — parent hover state affects children
- **Theme builder**: `Theme::builder().primary(Color::Red).build()` — 15-field builder with dark defaults
- **ListState filter**: `list.set_filter("rust")` — multi-token AND matching (same as TableState)
- **Animation callbacks**: `.on_complete()` for Tween/Keyframes/Sequence/Stagger, `.on_settle()` for Spring
- **Scatter plot**: `ui.scatter(&data, w, h)` — standalone braille scatter chart

### Changed
- Demo example: added "v0.8.0" tab showcasing all new features

## [0.7.2] — 2026-03-14

### Changed
- **Multi-token command palette filter**: `CommandPaletteState` search now uses the same multi-token AND logic as `TableState` — e.g. `"save buffer"` matches commands where label contains "save" and description contains "buffer"

### Fixed
- Register `demo_fire` and `demo_game` examples in `Cargo.toml`

### Added
- VHS tape file for DOOM fire demo recording (`demo_fire.tape`)

## [0.7.1] — 2026-03-14

### Changed
- **Multi-token table filter**: `TableState::set_filter` now splits input by whitespace and matches all tokens (AND logic) across any cell in a row — e.g. `"ERROR deploy"` matches rows where one cell contains "error" and another contains "deploy"

## [0.7.0] — 2026-03-14

### Features
- **Dashed borders**: `Border::Dashed` and `Border::DashedThick` variants for dashed/heavy-dashed box drawing
- **Kitty keyboard protocol**: `RunConfig { kitty_keyboard: true }` enables key release/repeat events via `KeyEventKind` — silently ignored on unsupported terminals
- **Color auto-downsampling**: `ColorDepth` enum with auto-detection from `$COLORTERM`/`$TERM`; `Color::downsampled()` converts RGB to 256/16-color; `RunConfig { color_depth }` for override
- **Scrollbar widget**: `ui.scrollbar(&scroll)` renders proportional thumb alongside `scrollable()` containers
- **Responsive breakpoints**: `Breakpoint` enum (`Xs`/`Sm`/`Md`/`Lg`/`Xl`) with `ui.breakpoint()` for terminal-width-adaptive layouts
- **OSC 52 clipboard API**: `ui.copy_to_clipboard(text)` writes to system clipboard via OSC 52 (works over SSH)
- **Enhanced DevTools overlay**: F12 now shows widget count, frame time, FPS, and terminal dimensions
- **Half-block image widget**: `HalfBlockImage` renders images at 2× vertical resolution using `▀` characters; `from_rgb()` always available, `from_dynamic()` behind `image` feature flag
- **AI native widgets**: `streaming_text()` with blinking cursor, `tool_approval()` with approve/reject buttons, `context_bar()` with token counts

### New Types
- `KeyEventKind` — `Press`, `Release`, `Repeat`
- `ColorDepth` — `TrueColor`, `EightBit`, `Basic`
- `Breakpoint` — `Xs`, `Sm`, `Md`, `Lg`, `Xl`
- `HalfBlockImage` — terminal-renderable image grid
- `StreamingTextState` — streaming text accumulator
- `ToolApprovalState` / `ApprovalAction` — tool call approval
- `ContextItem` — context bar entry with token count

### New Methods
- `Color::downsampled(ColorDepth)` — downsample to target depth
- `ColorDepth::detect()` — auto-detect from environment
- `ScrollState::content_height()`, `viewport_height()`, `progress()`
- `Context::scrollbar(&ScrollState)` — vertical scrollbar
- `Context::breakpoint()` — responsive width class
- `Context::copy_to_clipboard(text)` — OSC 52 clipboard
- `Context::image(&HalfBlockImage)` — half-block image render
- `Context::streaming_text(&mut StreamingTextState)` — streaming text
- `Context::tool_approval(&mut ToolApprovalState)` — tool approval widget
- `Context::context_bar(&[ContextItem])` — context bar
- `Context::key_release(char)`, `key_code_release(KeyCode)` — key release detection

### Feature Flags
- `image` — enables `HalfBlockImage::from_dynamic()` (adds `image` crate dependency)

## [0.6.1] — 2026-03-14

### Features
- **Table sorting**: click column header to sort ASC/DESC with ▲/▼ indicator — numeric sort when both values parse as numbers, lexicographic otherwise
- **Table filtering**: `set_filter()` applies case-insensitive substring match across all cells
- **Table pagination**: `page_size` field enables paged display with PageUp/PageDown navigation and "Page X/Y" footer
- **Rich text `line()`**: inline row with gap-0 for composing styled text segments
- **Rich text `line_wrap()`**: segment-aware word wrapping that preserves style boundaries
- **Markdown inline styles**: `markdown()` now renders **bold**, *italic*, and `code` with actual terminal styles

### New Methods on `TableState`
- `toggle_sort(column)` — sort by column, click again to reverse
- `sort_by(column)` — sort ascending by column
- `clear_sort()` — remove sorting
- `set_filter(text)` — filter visible rows
- `next_page()` / `prev_page()` — page navigation
- `total_pages()` — total page count
- `visible_indices()` — filtered + sorted row indices

### New Example
- `demo_table` — interactive showcase for table sorting, filtering, and pagination with 20-row dataset

## [0.6.0] — 2026-03-14

### Features
- **Select/Dropdown widget**: `select()` with `SelectState` — collapsible dropdown with keyboard and mouse support
- **Radio buttons**: `radio()` with `RadioState` — mutually exclusive option group with ●/○ markers
- **Multi-select**: `multi_select()` with `MultiSelectState` — checkbox-style [x]/[ ] selection with Space toggle
- **Tree view**: `tree()` with `TreeNode`/`TreeState` — hierarchical expandable tree with ▾/▸ icons
- **Virtual list**: `virtual_list()` — renders only visible items for large datasets with ↑/↓ indicators
- **Command palette**: `command_palette()` with `CommandPaletteState` — modal search overlay with fuzzy filtering
- **Markdown rendering**: `markdown()` — renders headings (#/##/###), bold, italic, lists, code, and horizontal rules
- **Key sequences**: `key_seq("gg")` — matches multi-character key sequences within a single frame
- **Password masking**: `TextInputState.masked` — displays input as `•` characters
- **Percentage-based sizing**: `w_pct()` / `h_pct()` — set container width/height as percentage of parent
- **Per-side borders**: `border_top()`, `border_right()`, `border_bottom()`, `border_left()`, `border_sides()` — show/hide individual border sides with `BorderSides` type

### Improvements
- 30+ widgets total (up from 20+)
- New state types exported: `SelectState`, `RadioState`, `MultiSelectState`, `TreeNode`, `TreeState`, `CommandPaletteState`, `PaletteCommand`

## [0.5.1] — 2026-03-14

### Documentation
- Added module-level rustdoc (`//!`) to all 10 public modules
- Documented `EventBuilder` and `TestBackend` public API in `test_utils`
- Documented `Direction` enum variants in `layout`
- Documented `max_length` fields and methods in `TextInputState` / `TextareaState`
- Removed hardcoded line count from README Architecture section

### Bug Fixes
- Fixed RNG infinite loop in demo_game — replaced LCG with xorshift64 for all 3 games
- Fixed MSRV clippy error — replaced `is_multiple_of(2)` with `% 2 == 0` (requires Rust 1.74+)
- Fixed game layout — nav pinned to top, game content centered vertically

## [0.5.0] — 2026-03-14

### Features
- **Design system overhaul**: container `bg()` now propagates to child text, borders, titles, and scroll indicators — no more split background/text rendering
- **Theme expansion**: added `surface_text`, `surface_hover` fields to Theme struct for readable text on elevated surfaces
- **5 new themes**: Dracula, Catppuccin, Nord, Solarized Dark, Tokyo Night (total 7 built-in themes)
- **Color utilities**: `Color::luminance()`, `Color::contrast_fg()`, `Color::blend()`, `Color::lighten()`, `Color::darken()`
- **Focus events**: `Event::FocusGained` / `Event::FocusLost` for terminal focus tracking; hover clears on focus loss
- **New widgets**: `button_with()` variants (Primary, Secondary, Danger, Ghost, Outline), `form_field()`, `form_submit()`, `bar_chart_grouped()`, `histogram()`, `line_chart()`, `bar_chart_styled()`
- **Justify modes**: `SpaceBetween`, `SpaceAround`, `SpaceEvenly` for flexbox-style distribution
- **Links**: `ui.link()` renders OSC 8 clickable hyperlinks
- **Canvas**: braille-based vector drawing with `line()`, `circle()`, `rect()`, `point()`
- **Animation**: `Sequence` chaining, `Stagger` for list animations, `LoopMode::PingPong`
- **Snapshot testing**: `TestBackend::to_string_trimmed()` for insta-based UI regression tests

### Bug Fixes
- Container background now correctly inherits to border characters, title text, and scroll indicators
- Modal centering respects `min_width` / `max_width` constraints
- Hover state properly clears when terminal loses focus (via `EnableFocusChange`)

### Improvements
- Demo example fully redesigned: tabbed navigation, theme-aware cards, all widgets showcased
- Demo website example: surface_text applied for readable text on colored backgrounds
- 4 new regression tests for background color inheritance
- 162 total tests passing

## [0.4.1] — 2025-12-26

### Features
- IME/Korean input support for text_input and textarea
- Text selection with mouse drag (border cell exclusion)
- Click-to-focus for interactive widgets

## [0.3.0] — 2025-12-21

### Features
- Data visualization: chart, histogram, bar_chart, sparkline
- Grid layout
- Error boundary with panic recovery
- Serde support (optional feature)
- Viewport culling for off-screen widgets
- FPS cap via `RunConfig::max_fps`

## [0.2.2] — 2025-12-18

### Features
- TestBackend for headless rendering
- Synchronized output (DECSET 2026)
- State safety improvements

## [0.2.0] — 2025-12-15

### Features
- Initial public release
- Immediate-mode API with row/col layout
- 15+ built-in widgets
- Double-buffer diff rendering
- Dark and light themes
