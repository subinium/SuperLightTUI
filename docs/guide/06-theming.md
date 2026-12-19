# Theming & Colors

SLT's theming system flows a `Theme` through all widgets automatically. Set a theme once and every widget picks up the colors without extra wiring.

## Preset Themes

SLT ships with 10 built-in themes:

| Theme | Constructor | Style | Primary color |
|-------|-------------|-------|---------------|
| **Dark** (default) | `Theme::dark()` | Dark | Cyan |
| **Light** | `Theme::light()` | Light | Blue (RGB) |
| **Dracula** | `Theme::dracula()` | Dark | Purple |
| **Catppuccin** (Mocha) | `Theme::catppuccin()` | Dark | Lavender |
| **Nord** | `Theme::nord()` | Dark | Frost blue |
| **Solarized Dark** | `Theme::solarized_dark()` | Dark | Blue |
| **Solarized Light** | `Theme::solarized_light()` | Light | Blue |
| **Tokyo Night** | `Theme::tokyo_night()` | Dark | Blue |
| **Gruvbox Dark** | `Theme::gruvbox_dark()` | Dark | Orange |
| **One Dark** | `Theme::one_dark()` | Dark | Blue |

### Usage with RunConfig

<!-- slt-check: {"name": "th_runconfig_theme", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{RunConfig, Theme};

fn main() -> std::io::Result<()> {
    let config = RunConfig::default().theme(Theme::dracula());

    slt::run_with(config, |ui| {
        ui.text("Styled by Dracula");
    })
}
```

## ThemeBuilder

Build a custom theme by overriding specific fields. Unset fields fall back to `Theme::dark()` defaults.

<!-- slt-check: {"name": "th_builder", "features": [], "context": "ui"} -->
```rust
use slt::{Color, Theme};

let theme = Theme::builder()
    .primary(Color::Rgb(255, 107, 107))
    .accent(Color::Cyan)
    .bg(Color::Rgb(20, 20, 30))
    .text(Color::Rgb(220, 220, 230))
    .is_dark(true)
    .build();
ui.set_theme(theme);
```

### Builder entry points

| Constructor | Pre-filled defaults | When to use |
|-------------|---------------------|-------------|
| `Theme::builder()` | `Theme::dark()` | Build a dark theme from scratch |
| `Theme::light_builder()` | `Theme::light()` | Build a light theme — keeps light bg/text/border defaults instead of dark ones (v0.19.2) |
| `Theme::builder_from(base)` | All fields of `base` | Derive a variant from any preset, override only the fields you want to change (v0.19.2) |

<!-- slt-check: {"name": "th_builder_entry_points", "features": [], "context": "ui"} -->
```rust
use slt::{Color, Theme};

// Nord with a custom primary — keeps Nord's frost/snow palette everywhere else.
let custom_nord = Theme::builder_from(Theme::nord())
    .primary(Color::Rgb(255, 0, 0))
    .build();
assert_eq!(custom_nord.bg, Theme::nord().bg);

// Light theme variant without re-specifying every light-mode field.
let my_light = Theme::light_builder()
    .primary(Color::Rgb(0, 100, 200))
    .build();
assert!(!my_light.is_dark);
ui.set_theme(custom_nord);
```

### `const fn` ThemeBuilder (v0.19.2)

Every `ThemeBuilder` setter is `const fn`, including `builder()`, `builder_from()`, `light_builder()`, `build()`, and all field setters (`primary`, `secondary`, `accent`, `text`, `text_dim`, `border`, `bg`, `success`, `warning`, `error`, `selected_bg`, `selected_fg`, `selection_bg`, `surface`, `surface_hover`, `surface_text`, `is_dark`, `spacing`). You can define themes at compile time:

<!-- slt-check: {"name": "th_const_builder", "features": [], "context": "module"} -->
```rust
use slt::{Color, Theme};

const MY_THEME: Theme = Theme::builder()
    .primary(Color::Rgb(0, 0, 0))
    .accent(Color::Cyan)
    .build();
```

Compile-time themes incur no runtime construction cost and let you embed branded palettes as `static` data alongside other UI constants.

### All 18 theme fields

| Field | Purpose |
|-------|---------|
| `primary` | Focused borders, highlights |
| `secondary` | Less prominent highlights |
| `accent` | Decorative elements |
| `text` | Default foreground text |
| `text_dim` | Secondary labels, hints |
| `border` | Unfocused container borders |
| `bg` | Background (often `Color::Reset` to inherit terminal bg) |
| `success` | Success states (toasts, indicators) |
| `warning` | Warning states |
| `error` | Error states |
| `selected_bg` | Selected list/table row background |
| `selected_fg` | Selected list/table row foreground |
| `selection_bg` | `Option<Color>`: selected text in `text_input` / `textarea`; `None` uses `selected_bg` / `selected_fg` (see `Theme::text_selection_style()`) |
| `surface` | Card backgrounds, elevated containers |
| `surface_hover` | Hover/active surface, one step brighter than `surface` |
| `surface_text` | Text color readable on `surface` backgrounds |
| `is_dark` | Whether this theme is dark mode |
| `spacing` | `Spacing` struct for consistent padding/margin/gap scale |
| `syntax` | Semantic code-highlighting palette |

> **Note (v0.17.0)**: `Theme` is now `#[non_exhaustive]`. Use `Theme::builder()` or preset constructors instead of struct literal syntax.

## Spacing Tokens

The `Spacing` struct provides a consistent spacing scale based on a configurable base unit (default: 1 cell).

<!-- slt-check: {"name": "th_spacing", "features": [], "context": "ui"} -->
```rust
let sp = ui.spacing();
ui.container().gap(sp.md()).col(|ui| {
    ui.container().p(sp.sm()).col(|ui| {
        ui.text("Consistent spacing");
    });
});
```

| Method | Value (base=1) |
|--------|----------------|
| `none()` | 0 |
| `xs()` | 1 |
| `sm()` | 2 |
| `md()` | 3 |
| `lg()` | 4 |
| `xl()` | 6 |
| `xxl()` | 8 |

Custom base: `Spacing::new(2)` doubles all values.

## ThemeColor (Semantic Tokens)

`ThemeColor` lets styles reference theme colors by name. Colors resolve automatically when the theme changes.

<!-- slt-check: {"name": "th_theme_color", "features": [], "context": "ui"} -->
```rust
use slt::{ContainerStyle, ThemeColor, Border};

const CARD: ContainerStyle = ContainerStyle::new()
    .border(Border::Rounded)
    .p(1)
    .theme_bg(ThemeColor::Surface);        // adapts to any theme
    // .theme_border_fg(ThemeColor::Primary) // optional

// Resolve in code:
let primary = ui.color(ThemeColor::Primary);
let surface = ui.theme().resolve(ThemeColor::Surface);

ui.container().apply(&CARD).col(|ui| {
    ui.text("Resolved tokens").fg(primary).bg(surface);
});
```

| Variant | Resolves to |
|---------|-------------|
| `Primary`, `Secondary`, `Accent`, `Text`, `TextDim`, `Border`, `Bg` | Corresponding theme field |
| `Success`, `Warning`, `Error` | Feedback colors |
| `SelectedBg`, `SelectedFg` | Selection colors |
| `Surface`, `SurfaceHover`, `SurfaceText` | Surface colors |
| `Info`, `Link`, `FocusRing` | Aliases for `primary` (future-extensible) |
| `Custom(Color)` | Literal passthrough |

## Contrast Helpers

<!-- slt-check: {"name": "th_contrast", "features": [], "context": "ui"} -->
```rust
use slt::Color;

let fg = Color::Rgb(205, 214, 244);
let bg = Color::Rgb(30, 30, 46);

// WCAG 2.1 contrast ratio (>= 4.5 for AA normal text)
let ratio = Color::contrast_ratio_f64(fg, bg);
let ok = Color::meets_contrast_aa(fg, bg);

// Auto-select readable text color for any background
let label_fg = ui.theme().contrast_text_on(bg);

// Blend color against theme background
let overlay = ui.theme().overlay_f64(Color::Cyan, 0.5);

ui.text(format!("ratio {ratio:.1}, AA: {ok}")).fg(label_fg).bg(overlay);
```

> **Note (v0.19.1)**: `Color::contrast_fg` and `Theme::contrast_text_on` use the WCAG 2.1 relative luminance threshold of `0.179`, not the previous `0.5`. Mid-tone backgrounds — Dracula purple (`Rgb(189, 147, 249)`, luminance ≈ 0.385), Solarized base1, Catppuccin lavender — now route to white text instead of black, matching WCAG AA contrast guidance. If you depended on the old midpoint behavior for stylistic reasons, override per-callsite with `WidgetColors` instead of relying on the default.

## Runtime Theme Switching

Change themes and dark mode on the fly inside your render closure:

<!-- slt-check: {"name": "th_runtime_switch", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{Color, Theme};

fn main() -> std::io::Result<()> {
    slt::run(|ui| {
        // Switch the entire theme
        if ui.key('t') {
            ui.set_theme(Theme::nord());
        }

        // Toggle dark mode
        if ui.key('d') {
            let dark = ui.is_dark_mode();
            ui.set_dark_mode(!dark);
        }

        // Pick a color based on current mode
        let accent = ui.light_dark(Color::Rgb(37, 99, 235), Color::Cyan);
        ui.text("Adaptive text").fg(accent);
    })
}
```

| Method | Description |
|--------|-------------|
| `ui.set_theme(theme)` | Replace the active theme for all subsequent widgets |
| `ui.is_dark_mode()` | Returns `true` if dark mode is active |
| `ui.set_dark_mode(bool)` | Enable or disable dark mode |
| `ui.light_dark(light, dark)` | Returns `light` in light mode, `dark` in dark mode |

### Theme files and hot reload

With the `serde` feature a theme can live in a TOML file: a `[theme]` table
(missing fields fall back to `Theme::dark()`) and an optional `[widgets]`
table. `ThemeFile::load(path)` / `ThemeFile::from_toml_str(src)` read one
once. The `theme-watch` feature adds `ThemeWatcher`, which watches the file and
hands back each saved version:

<!-- slt-check: {"name": "th_theme_watcher", "features": ["crossterm", "theme-watch"], "context": "module"} -->
```rust
use slt::{Color, Context, RunConfig, ThemeLoadError, ThemeWatcher};

fn main() -> std::io::Result<()> {
    let mut watcher = ThemeWatcher::new("theme.toml").map_err(std::io::Error::other)?;
    let config = RunConfig::default().theme(watcher.current().theme);
    slt::run_with(config, move |ui: &mut Context| {
        // Once per frame: Some only when a save parsed.
        if let Some(file) = watcher.poll() {
            ui.set_theme(file.theme);
        }
        // Why the file on disk is not the theme in use, until it is fixed.
        match watcher.last_error() {
            Some(ThemeLoadError::Parse(message)) => {
                ui.text(format!("theme.toml: {message}")).fg(Color::Red);
            }
            Some(error) => {
                ui.text(format!("theme.toml: {error}")).dim();
            }
            None => {}
        }
        ui.text("Edit theme.toml and save.");
    })
}
```

A save that does not parse, or a file that cannot be read for a moment while
an editor replaces it, leaves the last good theme in place
(`watcher.current()`), and an emptied file is taken for a save in progress.
Since 0.27.1 `poll()` prints nothing; the reason is in `watcher.last_error()`
(`ThemeLoadError::Parse` or `ThemeLoadError::Io`) and clears once the file
parses again. Earlier versions wrote it to stderr, on top of the UI.
`cargo run --example theme_hot_reload --features theme-watch` runs a demo.

## WidgetColors

Override individual widget colors without changing the global theme. Stateful widgets have a `_colored` variant that takes `&WidgetColors` as the last argument; `button` takes it as a chained `.colors(&c)`.

<!-- slt-check: {"name": "th_widget_colors", "features": [], "context": "ui", "setup": "let mut list_state = ListState::new(vec![\"a\", \"b\"]); let mut table_state = TableState::new(vec![\"Name\"], vec![vec![\"x\"]]);"} -->
```rust
use slt::{Color, WidgetColors};

let custom = WidgetColors::new()
    .fg(Color::White)
    .bg(Color::Rgb(30, 30, 46))
    .border(Color::Cyan)
    .accent(Color::Yellow);

// Builder method on button, _colored variant on stateful widgets
if ui.button("Save").colors(&custom).clicked { /* save */ }
ui.list_colored(&mut list_state, &custom);
ui.table_colored(&mut table_state, &custom);
```

### WidgetColors fields

| Field | Type | Purpose |
|-------|------|---------|
| `fg` | `Option<Color>` | Foreground color override |
| `bg` | `Option<Color>` | Background color override |
| `border` | `Option<Color>` | Border color override |
| `accent` | `Option<Color>` | Accent/highlight color override |
| `theme_fg` | `Option<ThemeColor>` | Theme-aware foreground (takes precedence over `fg`) |
| `theme_bg` | `Option<ThemeColor>` | Theme-aware background (takes precedence over `bg`) |
| `theme_border` | `Option<ThemeColor>` | Theme-aware border (takes precedence over `border`) |
| `theme_accent` | `Option<ThemeColor>` | Theme-aware accent (takes precedence over `accent`) |

Resolution order: `theme_*` > literal field > theme default. Use `resolve_fg(&theme, fallback)` etc. for resolution.

## WidgetTheme (Global Widget Defaults)

Set default colors for all instances of a widget type via `RunConfig`:

<!-- slt-check: {"name": "th_widget_theme", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{RunConfig, WidgetTheme, WidgetColors, Color};

fn main() -> std::io::Result<()> {
    let config = RunConfig::default()
        .widget_theme(
            WidgetTheme::new()
                .button(WidgetColors::new().accent(Color::Cyan))
                .table(WidgetColors::new().border(Color::Magenta))
        );

    slt::run_with(config, |ui| {
        ui.button("All cyan").show(); // uses WidgetTheme.button defaults
    })
}
```

Per-callsite overrides (`_colored(..)` or `.colors(..)`) still take precedence over `WidgetTheme` defaults.

### Per-callsite color overrides

| Widget | Override |
|--------|----------------|
| `button` | `button(label).colors(&colors)` (composes with `.variant(ButtonVariant::Danger)`) |
| `list` | `list_colored(&mut state, &colors)` |
| `table` | `table_colored(&mut state, &colors)` |
| `tabs` | `tabs_colored(&mut state, &colors)` |
| `text_input` | `text_input_colored(&mut state, &colors)` |
| `select` | `select_colored(&mut state, &colors)` |
| `radio` | `radio_colored(&mut state, &colors)` |
| `checkbox` | `checkbox_colored(label, checked, &colors)` |
| `toggle` | `toggle_colored(label, enabled, &colors)` |
| `separator` | `separator().color(color)` |
| `badge` | `badge(label).color(color)` |
| `stat` | `stat(label, value).color(color)` |
| `progress_bar` | `progress_bar(ratio, width).color(color)` |
| `line_chart` | `line_chart(data, w, h).color(color)` |
| `area_chart` | `area_chart(data, w, h).color(color)` |
| `help` | `help(bindings).key_color(c).text_color(c)` |

A builder argument cannot borrow `ui` again, so bind theme colors first:

<!-- slt-check: {"name": "th_bind_theme_color", "features": [], "context": "ui"} -->
```rust
let ok = ui.theme().success;
ui.badge("healthy").color(ok);
```

## Tailwind Palette

The `palette::tailwind` module provides all 22 Tailwind CSS color palettes as `const` values. Each palette has 11 shades from lightest (`c50`) to darkest (`c950`).

<!-- slt-check: {"name": "th_tailwind_shades", "features": [], "context": "ui"} -->
```rust
use slt::palette::tailwind::{BLUE, ROSE, SLATE};

// Access a specific shade
let primary = BLUE.c500;    // Rgb(59, 130, 246)
let danger  = ROSE.c600;    // Rgb(225, 29, 72)
let muted   = SLATE.c400;   // Rgb(148, 163, 184)

ui.text("Deploy").fg(primary);
ui.text("Delete").fg(danger);
ui.text("3 files changed").fg(muted);
```

### Shade levels

| Shade | Meaning |
|-------|---------|
| `c50` | Lightest |
| `c100` | |
| `c200` | |
| `c300` | |
| `c400` | |
| `c500` | Mid / default |
| `c600` | |
| `c700` | |
| `c800` | |
| `c900` | |
| `c950` | Darkest |

### All 22 palettes

**Neutrals:** `SLATE`, `GRAY`, `ZINC`, `NEUTRAL`, `STONE`

**Colors:** `RED`, `ORANGE`, `AMBER`, `YELLOW`, `LIME`, `GREEN`, `EMERALD`, `TEAL`, `CYAN`, `SKY`, `BLUE`, `INDIGO`, `VIOLET`, `PURPLE`, `FUCHSIA`, `PINK`, `ROSE`

### Building a theme from Tailwind palettes

<!-- slt-check: {"name": "th_tailwind_theme", "features": [], "context": "ui"} -->
```rust
use slt::{Theme, palette::tailwind::*};

let theme = Theme::builder()
    .primary(INDIGO.c500)
    .secondary(TEAL.c500)
    .accent(PINK.c500)
    .text(SLATE.c50)
    .text_dim(SLATE.c400)
    .border(SLATE.c700)
    .bg(SLATE.c950)
    .success(EMERALD.c500)
    .warning(AMBER.c500)
    .error(RED.c500)
    .surface(SLATE.c800)
    .surface_hover(SLATE.c700)
    .surface_text(SLATE.c300)
    .is_dark(true)
    .build();
ui.set_theme(theme);
```

## Color Utilities

### Creating colors

<!-- slt-check: {"name": "th_creating_colors", "features": [], "context": "ui"} -->
```rust
use slt::Color;

// 24-bit true color
let coral = Color::Rgb(255, 127, 80);

// 256-color palette index
let gray = Color::Indexed(240);

// Named ANSI colors
let red = Color::Red;
let bright = Color::LightCyan;

// Reset to terminal default
let default = Color::Reset;

for color in [coral, gray, red, bright, default] {
    ui.text("sample").fg(color);
}
```

### Named colors

`Black`, `Red`, `Green`, `Yellow`, `Blue`, `Magenta`, `Cyan`, `White`, `DarkGray`, `LightRed`, `LightGreen`, `LightYellow`, `LightBlue`, `LightMagenta`, `LightCyan`, `LightWhite`, `Reset`

### Blending and adjustment

<!-- slt-check: {"name": "th_blending", "features": [], "context": "ui"} -->
```rust
use slt::Color;

let white = Color::Rgb(255, 255, 255);
let black = Color::Rgb(0, 0, 0);
let blue = Color::Rgb(59, 130, 246);

// Alpha blending: blend(other, alpha)
// alpha=0.0 returns other, alpha=1.0 returns self
let gray = white.blend_f64(black, 0.5);  // ~Rgb(128, 128, 128)

// Lighten toward white (0.0 = unchanged, 1.0 = white)
let light_blue = blue.lighten_f64(0.3);

// Darken toward black (0.0 = unchanged, 1.0 = black)
let dark_blue = blue.darken_f64(0.3);

for color in [gray, light_blue, dark_blue] {
    ui.text("sample").fg(color);
}
```

### Luminance and contrast

<!-- slt-check: {"name": "th_luminance", "features": [], "context": "ui"} -->
```rust
use slt::Color;

let bg = Color::Rgb(30, 30, 46);

// Perceived brightness (0.0 = darkest, 1.0 = brightest)
let lum = bg.luminance_f64(); // ~0.013 (sRGB-linearized, BT.709 weights)

// Automatic readable foreground for a background color
// Returns black if luminance > 0.179 (WCAG threshold), white otherwise
let fg = Color::contrast_fg(bg); // Rgb(255, 255, 255)

ui.text(format!("luminance {lum:.3}")).fg(fg).bg(bg);
```

> **Note (v0.19.1)**: luminance (now `Color::luminance_f64`) applies the sRGB inverse transfer function (gamma decoding) to each channel before applying BT.709 weights `0.2126·R + 0.7152·G + 0.0722·B`. This matches the WCAG 2.1 relative luminance definition. Numerical results differ from pre-v0.19.1 — most notably, mid-tone colors land at lower luminance values than the old naive linear average produced. If your code compares `luminance_f64()` against a hardcoded threshold, re-check it against the new scale.


### Downsampling for terminal compatibility

<!-- slt-check: {"name": "th_downsampling", "features": [], "context": "ui"} -->
```rust
use slt::{Color, ColorDepth};

let color = Color::Rgb(59, 130, 246);

// TrueColor: returns unchanged
let true_c = color.downsampled(ColorDepth::TrueColor);

// EightBit: converts Rgb to nearest Indexed color
let eight = color.downsampled(ColorDepth::EightBit);

// Basic: converts to nearest named ANSI color
let basic = color.downsampled(ColorDepth::Basic);

assert_eq!(true_c, color);
for c in [eight, basic] {
    ui.text("sample").fg(c);
}
```

## ColorDepth

Represents the terminal's color capability.

| Variant | Colors | Description |
|---------|--------|-------------|
| `TrueColor` | 16M | 24-bit RGB |
| `EightBit` | 256 | xterm-256color palette |
| `Basic` | 16 | Standard ANSI colors |
| `NoColor` | 0 | Suppress foreground/background color escapes |

### Automatic detection

<!-- slt-check: {"name": "th_detect_depth", "features": [], "context": "ui"} -->
```rust
use slt::ColorDepth;

// Checks $COLORTERM for truecolor/24bit, then $TERM for 256color
let depth = ColorDepth::detect();
ui.text(format!("color depth: {depth:?}"));
```

### Setting via RunConfig

<!-- slt-check: {"name": "th_runconfig_depth", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{RunConfig, ColorDepth};

fn main() -> std::io::Result<()> {
    let config = RunConfig::default().color_depth(ColorDepth::EightBit);
    slt::run_with(config, |ui| {
        ui.text("Rendered with the 256-color palette");
    })
}
```

## Style Type

`Style` sets foreground, background, and text modifiers for a terminal cell.

<!-- slt-check: {"name": "th_style_type", "features": [], "context": "ui"} -->
```rust
use slt::{Style, Color, Modifiers};

// Builder pattern
let style = Style::new()
    .fg(Color::Cyan)
    .bg(Color::Rgb(30, 30, 46))
    .bold()
    .italic();

// Modifiers can also be combined with |
let mods = Modifiers::BOLD | Modifiers::UNDERLINE;
assert!(mods.contains(Modifiers::UNDERLINE));

ui.styled("Styled text", style);
```

### Available modifiers

| Modifier | Method | Constant |
|----------|--------|----------|
| Bold | `.bold()` | `Modifiers::BOLD` |
| Dim | `.dim()` | `Modifiers::DIM` |
| Italic | `.italic()` | `Modifiers::ITALIC` |
| Underline | `.underline()` | `Modifiers::UNDERLINE` |
| Reversed | `.reversed()` | `Modifiers::REVERSED` |
| Strikethrough | `.strikethrough()` | `Modifiers::STRIKETHROUGH` |
| Blink | `.blink()` | `Modifiers::BLINK` |
| Overline | `.overline()` | `Modifiers::OVERLINE` |

Underline color and style are independent `Style` fields configured with
`.underline_color(...)` and `.underline_style(...)`.

### Applying to text widgets

<!-- slt-check: {"name": "th_text_styles", "features": ["crossterm"], "context": "module"} -->
```rust
fn main() -> std::io::Result<()> {
    slt::run(|ui| {
        ui.text("bold cyan").bold().fg(Color::Cyan);
        ui.text("dimmed").dim();
        ui.text("warning").fg(Color::Yellow).italic();
    })
}
```

## ContainerStyle

Define reusable style recipes as `const` values and apply them to containers.

<!-- slt-check: {"name": "th_container_style", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{ContainerStyle, Border, Color};

const CARD: ContainerStyle = ContainerStyle::new()
    .border(Border::Rounded)
    .p(1)
    .bg(Color::Indexed(236));

const DANGER: ContainerStyle = ContainerStyle::new()
    .bg(Color::Red);

fn main() -> std::io::Result<()> {
    slt::run(|ui| {
        // Apply a single style
        ui.container().apply(&CARD).col(|ui| {
            ui.text("Card content");
        });

        // Compose multiple styles (last write wins)
        ui.container().apply(&CARD).apply(&DANGER).col(|ui| {
            ui.text("Danger card");
        });
    })
}
```

### Style inheritance with `extending()`

Define derived styles without duplicating fields:

<!-- slt-check: {"name": "th_extending", "features": [], "context": "module"} -->
```rust
use slt::{ContainerStyle, Border, ThemeColor};

const BUTTON: ContainerStyle = ContainerStyle::new()
    .border(Border::Rounded)
    .p(1);

const BUTTON_DANGER: ContainerStyle = ContainerStyle::extending(&BUTTON)
    .theme_bg(ThemeColor::Error);  // inherits border + padding from BUTTON
```

### ContainerStyle fields

`border`, `border_sides`, `border_style`, `bg`, `text_color`, `dark_bg`, `dark_border_style`, `padding`, `margin`, `gap`, `row_gap`, `col_gap`, `grow`, `align`, `align_self`, `justify`, `w`, `h`, `min_w`, `max_w`, `min_h`, `max_h`, `w_pct`, `h_pct`, `theme_bg`, `theme_text_color`, `theme_border_fg`, `extends`

All fields are `Option` -- unset fields leave the builder's current value unchanged. `theme_*` fields take precedence over their literal counterparts.

## Dark Mode Patterns

### Container-level dark mode overrides

Use `dark_bg()` and `dark_border_style()` on `ContainerBuilder` to set styles that apply only when dark mode is active:

<!-- slt-check: {"name": "th_dark_bg", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{Border, Color, Style};

fn main() -> std::io::Result<()> {
    slt::run(|ui| {
        ui.bordered(Border::Rounded)
            .bg(Color::Rgb(248, 250, 252))           // light mode bg
            .dark_bg(Color::Rgb(30, 30, 46))          // dark mode bg
            .dark_border_style(Style::new().fg(Color::Rgb(88, 91, 112)))
            .col(|ui| {
                ui.text("Adapts to dark/light mode");
            });
    })
}
```

### Using `light_dark()` for inline adaptation

<!-- slt-check: {"name": "th_light_dark", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::Color;

fn main() -> std::io::Result<()> {
    slt::run(|ui| {
        let text_color = ui.light_dark(
            Color::Rgb(15, 23, 42),   // dark text for light mode
            Color::Rgb(205, 214, 244) // light text for dark mode
        );
        ui.text("Adaptive").fg(text_color);
    })
}
```

### ContainerStyle with dark mode

<!-- slt-check: {"name": "th_container_style_dark", "features": [], "context": "module"} -->
```rust
use slt::{ContainerStyle, Border, Color};

const PANEL: ContainerStyle = ContainerStyle::new()
    .border(Border::Rounded)
    .p(1)
    .bg(Color::Rgb(241, 245, 249))
    .dark_bg(Color::Rgb(49, 50, 68));
```

## Related Docs

- [Quick start](01-quick-start.md) -- basic setup and style chaining
- [Widget guide](../reference/widgets.md) -- categorized widget reference
- [Patterns guide](03-patterns.md) -- common composition patterns
- [Design principles](../internals/design-principles.md) -- API philosophy
