# Common Patterns

This page is for the moment when “hello world” is no longer enough and a real app starts to form.

The goal is not to teach every API again.
It is to show how to keep SLT code readable as screens, widgets, and state grow.

## The default shape of a real SLT app

For most medium-sized apps, the most readable shape is:

- one plain Rust `App` struct for app state
- one top-level `run(...)` or `run_with(...)` closure
- a few `render_*` helper functions for big panels or screens
- occasional hooks for truly local persistent state

That keeps the public grammar small without turning the closure into a 400-line blob.

## Where state lives

App state in plain structs, hooks for local UI state, `use_memo` for derived
values and the [previous-frame rule](02-state.md#the-previous-frame-rule) are covered in the [State guide](02-state.md).

## Reduce repeated builder chains with helpers

Large SLT screens start to look noisy when the same builder chain repeats everywhere.
The fix is usually not a new framework.
It is a helper function.

<!-- slt-check: {"name": "pat_panel_helper", "features": [], "context": "module"} -->
```rust
use slt::{Border, Context};

fn panel(ui: &mut Context, title: &str, f: impl FnOnce(&mut Context)) {
    ui
        .bordered(Border::Rounded)
        .title(title)
        .p(1)
        .grow(1)
        .col(f);
}
```

This keeps the chaining style but moves the repetition out of the screen body.

## Components

A "component" in SLT is not a framework concept. There is no `Component` trait, no virtual DOM, no lifecycle hooks beyond the few state primitives you already know. A component is whatever helper function you find yourself extracting when the same shape repeats.

This section walks the four building blocks that make components ergonomic:

1. Functions for the shape itself
2. `use_state_keyed` for state that survives across frames inside the component
3. `provide` / `use_context` for values that propagate through deep trees
4. `.with` / `.with_if` for conditional styling

The order matters. Reach for the simpler tool first.

### Components as Functions (the canonical pattern)

The simplest reusable component is a free function that takes `&mut Context` and any explicit state it needs. No framework magic, no registration step.

<!-- slt-check: {"name": "pat_metric_card", "features": [], "context": "module"} -->
```rust
use slt::{Border, Context, Trend};

fn metric_card(ui: &mut Context, label: &str, value: f64, trend: Trend) {
    ui.bordered(Border::Single).p(1).col(|ui| {
        ui.text(label).dim();
        ui.text(format!("{:.1}", value)).bold();
        let arrow = match trend {
            Trend::Up => "▲",
            Trend::Down => "▼",
            // `Trend` is `#[non_exhaustive]`; future variants need a fallback.
            _ => "•",
        };
        ui.text(arrow);
    });
}
```

Usage from a screen:

<!-- slt-check: {"name": "pat_metric_card_usage", "features": [], "context": "module", "setup": "struct App { revenue: f64, p99_ms: f64, users: f64 } fn metric_card(_: &mut Context, _: &str, _: f64, _: Trend) {}"} -->
```rust
fn render_dashboard(ui: &mut Context, app: &App) {
    ui.row(|ui| {
        metric_card(ui, "Revenue", app.revenue, Trend::Up);
        metric_card(ui, "Latency p99", app.p99_ms, Trend::Down);
        metric_card(ui, "Active users", app.users, Trend::Up);
    });
}
```

Trade-offs:

- Fully explicit. Rust's ownership tells you exactly who reads and who mutates what.
- Type-safe. The compiler enforces parameter shapes at every call site.
- No hidden state. The function only renders; it does not remember anything between frames.

The cost is parameter count. When a component grows past four or five arguments, group related values into a small struct and pass `&Props` instead of repeating five-arg signatures across the codebase.

<!-- slt-check: {"name": "pat_metric_card_props", "features": [], "context": "module"} -->
```rust
struct MetricCardProps<'a> {
    label: &'a str,
    value: f64,
    trend: Trend,
    accent: Color,
}

fn metric_card(ui: &mut Context, p: &MetricCardProps<'_>) {
    ui.text(p.label).fg(p.accent);
    // ... value and trend render as in the function above
}
```

This is still "just a function." No ceremony.

### Component-local State with `use_state_keyed`

Sometimes a component needs state that must survive across frames but does not belong to the caller. A collapsible panel knows whether it is expanded. A pagination control knows the current page. Threading those values up through every call site pollutes the caller's API.

`use_state_keyed` is the answer. It is `use_state`, but keyed by an explicit id (`&'static str` or a runtime `String`) instead of by hook call order:

<!-- slt-check: {"name": "pat_expandable_card", "features": [], "context": "module"} -->
```rust
use slt::{Border, Context};

fn expandable_card(
    ui: &mut Context,
    id: &str,
    title: &str,
    body: impl FnOnce(&mut Context),
) {
    let expanded = ui.use_state_keyed_default::<bool>(id);
    ui.bordered(Border::Single).col(|ui| {
        let label = if *expanded.get(ui) { "▼" } else { "▶" };
        if ui.button(label).clicked {
            let v = *expanded.get(ui);
            *expanded.get_mut(ui) = !v;
        }
        ui.text(title).bold();
        if *expanded.get(ui) {
            body(ui);
        }
    });
}
```

Usage:

<!-- slt-check: {"name": "pat_expandable_card_usage", "features": [], "context": "ui", "setup": "fn expandable_card(ui: &mut Context, _: &str, _: &str, body: impl FnOnce(&mut Context)) { body(ui); }"} -->
```rust
expandable_card(ui, "card.networking", "Networking", |ui| {
    ui.text("eth0  192.168.1.42");
    ui.text("wlan0 10.0.0.7");
});

expandable_card(ui, "card.disks", "Disks", |ui| {
    ui.text("nvme0n1  931 GiB");
});
```

When you need a default different from `Default::default()`, pass an initializer to `use_state_keyed`:

<!-- slt-check: {"name": "pat_keyed_state_init", "features": [], "context": "ui"} -->
```rust
let page = ui.use_state_keyed("pager", || 1usize);
ui.text(format!("page {}", page.get(ui)));
```

Rules of the road:

- IDs are strings (`&'static str` literals or `format!`-built `String`s). Pick something descriptive — `"card.networking"`, `"pager.users"`, not `"x"`.
- Two calls with the same id at the same scope share state. This is sometimes what you want (siblings agreeing on a value) and sometimes a bug (two unrelated cards collapsing together). When in doubt, suffix with the data key: `"card.disks"` vs `"card.networking"`.
- Unlike positional `use_state`, keyed state does not depend on call order. You can branch around a keyed-state read without losing the value next frame.
- `use_state_named` is a deprecated alias of `use_state_keyed`; both read and write the same slot for a given id.
- For the full method surface on the returned `State<T>`, see the [State API guide](../reference/state.md).

### Context Injection with `ui.provide` / `ui.use_context`

Some values want to propagate through a deep tree without being passed to every function. The classic examples are theme, the current user, and feature flags. Threading them through ten render helpers is parameter-drilling, and it makes refactoring painful.

`provide` makes a value available inside a closure. Anything inside that closure can read it via `use_context`:

<!-- slt-check: {"name": "pat_provide_context", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::Context;

#[derive(Clone)]
struct AppContext {
    username: String,
    show_debug: bool,
}

fn main() -> std::io::Result<()> {
    slt::run(|ui| {
        let app = AppContext {
            username: "sb".into(),
            show_debug: true,
        };
        ui.provide(app, |ui| {
            render_home(ui);
        });
    })
}

fn render_home(ui: &mut Context) {
    // `use_context` returns `&T`, which borrows `ui`. Take an owned snapshot
    // before calling methods that need `&mut ui`.
    let app = ui.use_context::<AppContext>().clone();
    ui.text(format!("Hello, {}", app.username));
    if app.show_debug {
        ui.text("debug mode on").dim();
    }
}
```

How it behaves:

- **Scoped.** The value is alive only inside the body closure passed to `provide`. Outside that closure, `use_context::<AppContext>()` panics — there is no value.
- **Shadowing.** Nested `provide` calls of the same type shadow the outer one for the duration of the inner closure. Think of it as a LIFO stack, one stack per `TypeId`.
- **Optional reads.** `try_use_context::<T>() -> Option<&T>` returns `None` instead of panicking. Use it when a component should work both inside and outside the provider.
- **Snapshot before rendering.** A context reference borrows `ui`. Copy or clone
  only the fields a component needs before the next `ui.*` call; do not hold
  `&T` across calls that mutably borrow `ui`.

<!-- slt-check: {"name": "pat_try_use_context", "features": [], "context": "module", "setup": "#[derive(Clone)] struct AppContext { username: String }"} -->
```rust
fn render_footer(ui: &mut Context) {
    if let Some(app) = ui.try_use_context::<AppContext>().cloned() {
        ui.text(format!("logged in as {}", app.username)).dim();
    } else {
        ui.text("anonymous").dim();
    }
}
```

When *not* to use context:

- The value lives in your top-level app struct and you already pass `&mut App` around. Do not duplicate it into context.
- The value is needed by exactly one render helper that is two scope levels away. A parameter is clearer.

A good heuristic: reach for `provide` when the same value is needed by three or more render helpers across two or more scope levels.

### Conditional Styling with `.with_if`

Conditional styling is everywhere — a row that highlights when selected, a label that turns red when invalid, a panel that highlights when focused. Without help, this clutters the call site:

<!-- slt-check: {"name": "pat_style_without_with_if", "features": [], "context": "ui", "setup": "let is_error = true; let is_selected = false;"} -->
```rust
let mut t = ui.text("Status");
if is_error {
    t = t.bold().fg(Color::Red);
}
if is_selected {
    t.bg(Color::DarkGray);
}
```

`.with_if(cond, modifier)` compresses that into a chain that reads top-to-bottom:

<!-- slt-check: {"name": "pat_text_with_if", "features": [], "context": "ui", "setup": "let is_error = true; let is_selected = false;"} -->
```rust
ui.text("Status")
    .with_if(is_error, |t| {
        t.bold().fg(Color::Red);
    })
    .with_if(is_selected, |t| {
        t.bg(Color::DarkGray);
    });
```

The closure runs only when the condition is true. The modifier receives a mutable handle to the same builder, so you can chain any styling method inside.

For unconditional grouping — factoring shared modifier blocks out of multiple call sites — use `.with(modifier)`:

<!-- slt-check: {"name": "pat_text_with", "features": [], "context": "ui"} -->
```rust
// The helper receives a `Text` builder for the same element.
fn dim_label(t: Text<'_>) {
    t.dim().italic();
}

ui.text("uptime: 3d 4h").with(dim_label);
ui.text("region: us-west-2").with(dim_label);
```

Container builders (`bordered`, `container`, `row`/`col` builders) also have
`.with_if`, but the closure shape differs. `ContainerBuilder` is a by-value
builder, so its closure takes the builder and must **return** it
(`FnOnce(ContainerBuilder) -> ContainerBuilder`), while the text version takes
a `Text` for the same element and returns `()`:

<!-- slt-check: {"name": "pat_container_with_if", "features": [], "context": "ui", "setup": "let panel_focused = true;"} -->
```rust
ui
    .bordered(Border::Single)
    .with_if(panel_focused, |c| c.title("(focused)").p(2))
    .col(|ui| {
        ui.text("panel body");
    });
```

> **Disabled is a state, not a style.** `.with_if` only changes how something
> *looks*: a button styled to look disabled is still focusable and still
> reports `clicked`. Wrap it in `ui.disabled(cond, ..)` instead. Widgets inside
> keep their focus slot (later focus indices do not shift when `cond`
> toggles), but Tab and clicks skip them, they ignore clicks, Enter, Space and
> typing, render dimmed, and report `Response::disabled`. The same snippet is
> compiled in [Interaction guide](04-interaction.md) and as the rustdoc example of
> `Context::disabled`.

<!-- slt-check: {"name": "pat_disabled_scope", "features": [], "context": "ui", "setup": "let form_valid = false; fn save() {}"} -->
```rust
let submit = ui.disabled(!form_valid, |ui| ui.button("Save").show());
if submit.clicked {
    save(); // never runs while the form is invalid
}
```

### When to use which

| Pattern | Use when | Example scenarios |
|---|---|---|
| Function + explicit args | Small components, fewer than 3-4 params | `metric_card`, `header_row`, `kv_pair` |
| `use_state_keyed` | Component has LOCAL state that should survive across frames | collapsible panel, pagination cursor, sort direction |
| `provide` / `use_context` | Values cross 3+ scope levels | theme, logged-in user, feature flags, request id |
| `.with_if` | Styling depends on a runtime condition | selected row, error text, focused panel |
| `.with` | Factor shared style blocks out of multiple call sites | "dim label", "code-style text", "subtle border" |

### Anti-patterns

These look tempting but make code harder, not easier:

- **Reaching for context when a parameter is clearer.** If a value is used in one helper, just pass it. Context is for values that propagate, not for "I do not feel like typing the parameter."
- **Using `use_state_keyed` for app-level state.** Page-level state, selected tab, current user — these belong in your top-level `App` struct so that tests, persistence, and refactors stay sane. Keyed state is for state that is genuinely local to a component instance.

- **Reusing the same id by accident.** `expandable_card(ui, "card", ...)` called five times shares one boolean across all five cards. Pick ids that name the *instance*, not the *kind*.
- **Nesting `provide` purely to "override defaults."** If you find yourself wrapping every render helper in a fresh `provide`, the value should probably be a parameter or a method argument instead.

For full working apps that combine these patterns, see the [Cookbook](../reference/cookbook.md). For the per-method reference on `State<T>` and friends, see the [State API guide](../reference/state.md). For the single-file AI-oriented reference, see the [Complete reference](../reference/complete-reference.md).

## Split big screens into render helpers

<!-- slt-check: {"name": "pat_render_helpers", "features": [], "context": "module", "setup": "fn panel(ui: &mut Context, _: &str, f: impl FnOnce(&mut Context)) { ui.col(f); } struct App { sidebar: ListState } impl App { fn current_title(&self) -> String { String::new() } }"} -->
```rust
fn render_sidebar(ui: &mut Context, app: &mut App) {
    ui.text("Navigation").bold();
    ui.list(&mut app.sidebar);
}

fn render_content(ui: &mut Context, app: &mut App) {
    ui.text(format!("Selected: {}", app.current_title()));
}

fn render_app(ui: &mut Context, app: &mut App) {
    ui.row(|ui| {
        panel(ui, "Sidebar", |ui| render_sidebar(ui, app));
        panel(ui, "Content", |ui| render_content(ui, app));
    });
}
```

If a closure becomes hard to scan, extract render helpers before inventing a new abstraction layer.

## Forms and validation

<!-- slt-check: {"name": "pat_form_validation", "features": [], "context": "ui"} -->
```rust
let mut email = TextInputState::with_placeholder("you@example.com");
ui.text_input(&mut email);
email.validate_now(|value| {
    if value.contains('@') {
        Ok(())
    } else {
        Err("Invalid email".into())
    }
});
```

For larger forms, reach for `FormField` and `FormState`.

## Focus and keyboard shortcuts

<!-- slt-check: {"name": "pat_shortcuts_after_widgets", "features": [], "context": "ui", "setup": "let mut search = TextInputState::new(); let mut results = ListState::new(vec![\"a\"]); fn submit() {} fn close_overlay() {}"} -->
```rust
// Render widgets first...
ui.text_input(&mut search);
ui.list(&mut results);

// ...then check shortcuts. Only keys no widget consumed reach these checks.
if ui.key('q') {
    ui.quit();
}
if ui.key_code(KeyCode::Enter) {
    submit();
}
if ui.raw_key_code(KeyCode::Esc) {
    close_overlay();
}
```

### Shortcuts vs focused inputs

While a text-entry widget (`text_input`, `textarea`, `form_field`, an open
`command_palette`) holds focus, `ui.key(...)`, `ui.key_code(...)`,
`ui.key_mod(...)`, `ui.consume_key*(...)` and `ui.shortcut(...)` skip the keys
it edits with: printable characters without Ctrl / Super / Meta, Backspace,
Delete, Left, Right, Home and End (and Enter, Up, Down for multi-line
editors). The rule holds whether the check runs before or after the widget, so
typing `q` into a field never also fires a `q` shortcut. Esc, Tab, F-keys and
Ctrl/Super/Meta chords still reach shortcuts.

A single-line `text_input` leaves Up and Down to the app (while no suggestion
popup is open) and reports Enter as `Response::submitted`, so a search prompt
above a result list keeps the list navigable while it has focus. For a one-row
prompt, build the state with `TextInputState::new().inline(true)` (a borderless
row; see [Inline text input](../reference/widgets.md#inline-text-input)) rather
than using a one-row `textarea`, which owns Enter, Up and Down.

`ui.shortcut(code, modifiers)` matches the modifiers exactly (Shift is ignored
for characters), so `Ctrl+S` and plain `s` are different shortcuts.

Use `raw_*` queries (`raw_key`, `raw_key_code`, `raw_key_mod`) for keys that
must work regardless of modal state or text focus. They still skip events a
widget already consumed.

## Screen helpers and navigation

<!-- slt-check: {"name": "pat_screens", "features": [], "context": "ui", "setup": "let mut screens = ScreenState::new(\"home\");"} -->
```rust
ui.screen("home", &mut screens, |ui| {
    ui.text("Home").bold();
});

ui.screen("settings", &mut screens, |ui| {
    ui.text("Settings");
});
```

Use `screen(name, &mut screens, ...)` when you want declarative rendering that only runs for the active screen. Each screen gets isolated hook state and focus. Navigate from **inside** a `screen(...)` closure with `ui.push_screen(name)`,
`ui.pop_screen()`, or `ui.reset_screen()` when you need explicit navigation transitions. The state changes when the active closure returns, but the destination renders on the next frame so source and destination content never share one terminal buffer.

## Modal, overlay, and screen composition

<!-- slt-check: {"name": "pat_screens_and_modal", "features": [], "context": "ui", "setup": "let mut screens = ScreenState::new(\"home\"); let show_modal = false;"} -->
```rust
ui.screen("home", &mut screens, |ui| {
    if ui.button("Settings").clicked {
        ui.push_screen("settings");
    }
});

ui.screen("settings", &mut screens, |ui| {
    if ui.button("Back").clicked {
        ui.pop_screen();
    }
});

if show_modal {
    ui.modal(|ui| {
        ui.text("Confirm?").bold();
    });
}
```

Use screens for view-level navigation and modal/overlay for transient UI layers.

## Error boundaries and recovery

<!-- slt-check: {"name": "pat_error_boundary", "features": [], "context": "ui"} -->
```rust
ui.error_boundary(|ui| {
    ui.text("Protected subtree");
});
```

Use `error_boundary` or `error_boundary_with` when you want one subtree to fail without taking down the whole app.
This is especially useful for experimental widgets, user-generated content, or plugins.
Deferred raw-draw callbacks run after Context layout, outside this build-stage
boundary. Use `draw_with_fallback` for a render-stage fallback; an unhandled raw
draw panic restores frame/clip state before it is rethrown.

## Custom widgets: focus and interaction

<!-- slt-check: {"name": "pat_custom_focus_interaction", "features": [], "context": "ui"} -->
```rust
let focused = ui.register_focusable();
let response = ui.interaction();

if response.hovered {
    ui.tooltip("Hovered");
}
if focused && ui.key_code(KeyCode::Enter) {
    ui.text("activated");
}
```

Use `register_focusable()` when the widget needs keyboard participation.
Use `interaction()` when the widget needs click/hover without wrapping everything in a container.

## Async background messages

<!-- slt-check: {"name": "pat_async_messages", "features": ["async"], "context": "module", "tokio": true} -->
```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let run = slt::run_async(|ui, messages: &mut Vec<String>| {
        for message in messages.drain(..) {
            ui.text(message);
        }
    })?;

    let tx = run.sender();
    tx.send("Background work done".into()).await?;
    run.cancel_and_join().await.map_err(std::io::Error::other)?;
    Ok(())
}
```

Enable with the `async` feature.

## Animation patterns

<!-- slt-check: {"name": "pat_animation", "features": [], "context": "ui", "setup": "let hovered = false; let items = vec![String::from(\"one\"), String::from(\"two\")];"} -->
```rust
// Animations are state: create them once (app struct or `use_state`), not
// every frame. They are built inline here only to keep the example short.

// Tween: smooth transition over N ticks
let mut fade = Tween::new(0.0, 1.0, 30);
let opacity = fade.value(ui.tick());

// Spring: physics-based, responds to target changes
let mut spring = Spring::new(0.0, 0.2, 0.85);
if hovered {
    spring.set_target(1.0);
} else {
    spring.set_target(0.0);
}
spring.tick();
let scale = spring.value();

// Stagger: offset animation across list items
let mut stagger = Stagger::new(0.0, 1.0, 20).delay(3).items(items.len());
for (i, item) in items.iter().enumerate() {
    let alpha = stagger.value(ui.tick(), i);
    ui.text(item)
        .fg(Color::Rgb(255, 255, (alpha * 255.0) as u8));
}
ui.text(format!("opacity {opacity:.2}, scale {scale:.2}"));
```

Animation types are standalone structs that compute values from `ui.tick()`.
Pass computed values to style and layout methods.
See `docs/guide/07-animation.md` for the full API.

## Responsive layout

<!-- slt-check: {"name": "pat_responsive_breakpoint", "features": [], "context": "ui"} -->
```rust
match ui.breakpoint() {
    Breakpoint::Xs | Breakpoint::Sm => {
        ui.col(|ui| { ui.text("stacked layout"); });
    }
    _ => {
        ui.row(|ui| { ui.text("side-by-side layout"); });
    }
};
```

Use `breakpoint()` for width-dependent layout decisions.
ContainerBuilder also supports responsive methods like `.gap_sm(1).gap_lg(2)`.

## Custom widgets

<!-- slt-check: {"name": "pat_custom_widget_trait", "features": [], "context": "module"} -->
```rust
use slt::{Color, Context, Style, Widget};

struct Rating {
    value: u8,
    max: u8,
}

impl Widget for Rating {
    type Response = bool;

    fn ui(&mut self, ui: &mut Context) -> bool {
        let focused = ui.register_focusable();
        let mut changed = false;

        if focused {
            if ui.key('+') && self.value < self.max {
                self.value += 1;
                changed = true;
            }
            if ui.key('-') && self.value > 0 {
                self.value -= 1;
                changed = true;
            }
        }

        let stars: String = (0..self.max)
            .map(|i| if i < self.value { '★' } else { '☆' })
            .collect();
        ui.styled(
            stars,
            Style::new().fg(if focused {
                Color::Yellow
            } else {
                Color::White
            }),
        );
        changed
    }
}
```

If you add a new built-in widget to the library itself, also follow the checklist in `CONTRIBUTING.md`.

## Testing and verification

<!-- slt-check: {"name": "pat_test_backend", "features": [], "context": "module"} -->
```rust
use slt::TestBackend;

#[test]
fn renders_hello() {
    let mut backend = TestBackend::new(40, 10);
    backend.render(|ui| {
        ui.text("Hello");
    });

    backend.assert_contains("Hello");
}
```

Use `TestBackend` for headless rendering checks and snapshot-style assertions.
For runtime-contract work, add a custom `Backend` + `frame()` test too.

## Heuristics that keep SLT readable

- If a builder chain repeats three times, extract a helper.
- If a closure becomes hard to scan, split it into `render_*` functions.
- If state is shared across screens, move it into your app struct.
- If state is local to one subtree, hooks are fine.
- If behavior depends on [previous-frame](02-state.md#the-previous-frame-rule) data, test at least two frames.

SLT stays pleasant when you keep the public grammar small even as the codebase grows.
