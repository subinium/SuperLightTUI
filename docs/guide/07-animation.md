# Animation

SLT has two layers of animation:

1. **Quick transitions** — `ui.animate_bool(...)` and `ui.animate_value(...)`
   are `Context` methods that keep their own state. Use them like a CSS
   `transition`: hand in the target, get back the current in-between value.
2. **Animation structs** — `Tween`, `Spring`, `Keyframes`, `Sequence`, and
   `Stagger` are standalone structs you own. Use them for custom easing,
   physics, multi-stop timelines, or looping.

Both compute an `f64` that you pass to style or layout methods yourself. The
animation structs measure their duration either in frames or in time; see
[Frames or time](#frames-or-time).

## Quick transitions (CSS-transition-like)

<!-- slt-check: {"name": "an_quick_transitions", "features": [], "context": "module"} -->
```rust
use slt::{Color, Context};

fn sidebar(ui: &mut Context, open: bool, progress: f64) {
    // 0.0..=1.0, tweens toward 1.0 while `open` is true and back to 0.0 when
    // false. Default duration: `slt::anim::DEFAULT_ANIMATE_TICKS` (12 ticks,
    // ~200 ms at the default 16 ms tick rate).
    let t = ui.animate_bool("sidebar.open", open);
    ui.text("Sidebar").ml((t * 20.0) as u32);

    // Any f64 target with an explicit duration in ticks (linear easing).
    // Changing `progress` mid-flight retargets from the current value — no jump.
    let width = ui.animate_value("loading.bar", progress * 40.0, 30);
    let filled = "#".repeat(width as usize);
    ui.text(filled).fg(Color::Green);
}
```

Signatures:

- `ui.animate_bool(id: &'static str, value: bool) -> f64`
- `ui.animate_value(id: &'static str, target: f64, duration_ticks: u64) -> f64`

Rules:

- **`id` is the state key.** All `animate_bool` / `animate_value` calls share
  one namespace per context — use a unique id per call site, or two call sites
  drive the same tween.

- **First call snaps.** On the first frame the value starts at the target, so
  widgets that mount in their final state don't animate in. To animate on
  mount, start with the "off" target and flip it on a later frame.
- **`duration_ticks == 0`** snaps immediately.
- Easing is linear. Reach for `Tween` (custom easing) or `Spring` (frequently
  changing targets) below when that is not enough.

## Animation structs

The rest of this page covers the struct-based API. These are standalone
structs, not Context methods: you create them once outside the frame closure
and sample them each frame.

<!-- slt-check: {"name": "an_struct_overview", "features": [], "context": "ui", "setup": "use slt::anim::ease_out_quad;"} -->
```rust
let mut fade = Tween::new(0.0, 1.0, 30).easing(ease_out_quad);
fade.reset(ui.tick());

// Each frame: compute the value, use it however you want
let opacity = fade.value(ui.tick());
ui.text("Hello").fg(Color::Rgb(255, 255, (255.0 * opacity) as u8));
```

## Frames or time

Every animation struct runs on one of two timelines, chosen when you build it:

| | Frame count | Time |
|---|---|---|
| Clock | `ui.tick()`: a `u64` that grows by one per rendered frame | `ui.time()`: a `Duration` since the first frame, on the frame clock |
| Build | `Tween::new(from, to, ticks)`, `Keyframes::new(ticks)`, `Sequence::then(.., ticks, ..)`, `Stagger::new(.., ticks).delay(ticks)` | `Tween::over(from, to, duration)`, `Keyframes::over(duration)`, `Sequence::then_over(.., duration, ..)`, `Stagger::over(.., duration).delay_for(duration)` |
| Start / sample | `reset(ui.tick())`, `value(ui.tick())` | `reset_at(ui.time())`, `value_at(ui.time())` |
| `Spring` | `.tick()`: one step per call | `.tick_at(ui.time())`: one step per 16 ms |
| Length | Follows the frame rate | The same at any frame rate |

A frame-count animation lasts a number of rendered frames. At the default
16 ms `tick_rate` 30 ticks is about half a second; with
`RunConfig::tick_rate(Duration::from_millis(100))` the same 30 ticks take three
seconds, and a slow frame (a large document, a slow terminal) stretches it.
A `Duration` animation is measured on the frame clock, the clock behind
`ui.schedule`, `ui.every`, `ui.debounce` and `ui.elapsed`: 500 ms is 500 ms at
any tick rate, and a late frame shows the value for the time it actually
draws at.

<!-- slt-check: {"name": "an_frames_or_time", "features": [], "context": "ui", "setup": "use std::time::Duration;"} -->
```rust
// Built once, outside the frame closure in a real app.
let mut slide = Tween::over(0.0, 20.0, Duration::from_millis(250));
slide.reset_at(ui.time());

// Each frame:
let x = slide.value_at(ui.time()) as u32;
ui.text("sliding").ml(x);
```

Use one timeline per animation: sampling a `Duration` animation with
`value(tick)` (or a tick-count one with `value_at`) panics in debug builds.
`ui.time()` is read once at the start of the frame, so every animation in a
frame sees the same time, and under `TestBackend::advance_time` it moves only
when the test advances the clock.

The other timed helpers come in the same two forms:

| Frame count | Time |
|---|---|
| `ui.notify(msg, level)`: 180 frames | `ui.notify_for(msg, level, duration)` |
| `ui.key_chord_timeout(seq, ticks)` (`ui.key_chord` uses 60 ticks) | `ui.key_chord_within(seq, duration)` |
| `ui.animate_bool` / `ui.animate_value(id, target, ticks)` | Not yet; use `Tween::over` |
| `ToastState::push(.., tick, ticks)` and `info` / `success` / `warning` / `error` (30 / 30 / 50 / 80 ticks) | Not yet; use `ui.notify_for` |

How rendering keeps up:

- `RunConfig::default().tick_rate(Duration::from_millis(16))` controls the polling interval (default 16ms / ~60fps).
- Lower `tick_rate` = smoother animations but more CPU usage.
- With `RunConfig::idle_redraw(false)` an idle loop renders nothing, and
  `ui.tick()` advances only on rendered frames. A running `Tween`, `Spring`,
  `Keyframes`, `Sequence` or `Stagger` that is sampled during a frame asks for
  the next tick by itself, so it plays at the same speed; once it finishes
  the loop goes quiet. An animation you drive from `ui.tick()` or `ui.time()`
  yourself must call `ui.request_frame()` while it runs.

## Animation types

### Tween

Linear interpolation from A to B over a fixed number of ticks, or over a
`Duration` with `Tween::over`.

<!-- slt-check: {"name": "an_tween", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{Tween, Context, Color};
use slt::anim::ease_out_quad;

fn main() -> std::io::Result<()> {
    let mut tween = Tween::new(0.0, 100.0, 60)
        .easing(ease_out_quad);

    slt::run(|ui: &mut Context| {
        if ui.tick() == 0 {
            tween.reset(ui.tick());
        }
        let x = tween.value(ui.tick()) as u32;
        ui.text("sliding").ml(x).fg(Color::Cyan);
    })
}
```

The same with a duration in time, so the slide takes a second at any tick
rate:

<!-- slt-check: {"name": "an_tween_over", "features": ["crossterm"], "context": "module"} -->
```rust
use std::time::Duration;

use slt::anim::ease_out_quad;
use slt::{Color, Context, Tween};

fn main() -> std::io::Result<()> {
    let mut tween = Tween::over(0.0, 100.0, Duration::from_secs(1)).easing(ease_out_quad);

    slt::run(|ui: &mut Context| {
        if ui.tick() == 0 {
            tween.reset_at(ui.time());
        }
        let x = tween.value_at(ui.time()) as u32;
        ui.text("sliding").ml(x).fg(Color::Cyan);
    })
}
```

Key methods:
- `Tween::new(from, to, duration_ticks)` — constructor, linear easing by default
- `Tween::over(from, to, duration)` — constructor with a `Duration`
- `.easing(fn)` — set easing function (builder)
- `.on_complete(fn)` — callback when done (builder)
- `.reset(tick)` / `.reset_at(time)` — start/restart the tween
- `.value(tick) -> f64` / `.value_at(time) -> f64` — sample current value
- `.is_done() -> bool` — completion check

### Spring

Physics-based damped harmonic oscillator. Unlike Tween, Spring has no fixed duration -- it settles naturally based on stiffness and damping.

<!-- slt-check: {"name": "an_spring", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{Spring, Context};

fn main() -> std::io::Result<()> {
    let mut spring = Spring::new(0.0, 0.2, 0.85);

    // Hover needs every pointer move: MouseMode::Hover (clicks work by default).
    let config = slt::RunConfig::default().mouse_mode(slt::MouseMode::Hover);
    slt::run_with(config, |ui: &mut Context| {
        let hovered = ui.button("Hover me").hovered;
        spring.set_target(if hovered { 10.0 } else { 0.0 });
        spring.tick();

        let offset = spring.value() as u32;
        ui.text("bouncy").ml(offset);
    })
}
```

Key methods:
- `Spring::new(initial, stiffness, damping)` — constructor
  - `stiffness`: acceleration per unit displacement (`0.1`..`0.5`)
  - `damping`: per-tick velocity multiplier, must satisfy `0.0 < damping < 1.0` (`0.8`..`0.95`). Both bounds are enforced via `debug_assert!` in `Spring::new` (v0.19.1); release builds do not panic but values outside this range conserve or amplify energy and never settle.
- `.on_settle(fn)` — callback when settled (builder)
- `.set_target(value)` — change the goal position (interactive use)
- `.tick()` — advance simulation by one frame (call once per frame)
- `.tick_at(ui.time())` — advance the simulation by frame-clock time instead,
  one step per 16 ms since the last call (call once per frame, instead of
  `.tick()`). The spring then moves the same at any tick rate. The first call,
  and the first after `.set_target()` moves a spring at rest, runs one step; a
  gap of more than 16 s puts the spring at rest on its target.
- `.value() -> f64` — current position
- `.is_settled() -> bool` — true when velocity and distance are both < 0.01

Spring does not use `reset(tick)`. Call `.tick()` (or `.tick_at(ui.time())`) every frame and `.set_target()` to change direction.

> **Damping note**: This `damping` is *not* the standard ODE damping ratio ζ — it is a velocity multiplier applied each tick (`velocity *= damping` after the spring force). A value of `1.0` would conserve energy (eternal oscillation); `> 1.0` would amplify it. The recommended `0.80..=0.95` range covers fast-settle to slow-bouncy UI feel.

### Keyframes

Multi-stop timeline animation, like CSS `@keyframes`. Each segment between stops can use its own easing.

<!-- slt-check: {"name": "an_keyframes", "features": [], "context": "ui"} -->
```rust
use slt::anim::{Keyframes, LoopMode, ease_out_quad, ease_in_cubic};

let mut kf = Keyframes::new(90)
    .stop(0.0, 0.0)       // start at 0
    .stop(0.3, 100.0)     // ramp up to 100 at 30%
    .stop(0.7, 100.0)     // hold at 100 until 70%
    .stop(1.0, 40.0)      // ease down to 40
    .segment_easing(0, ease_out_quad)
    .segment_easing(2, ease_in_cubic)
    .loop_mode(LoopMode::PingPong);

kf.reset(ui.tick());
let brightness = kf.value(ui.tick());
ui.text(format!("brightness {brightness:.0}"));
```

Key methods:
- `Keyframes::new(duration_ticks)` / `Keyframes::over(duration)` — constructor
- `.stop(position, value)` — add a stop at normalized position `[0.0, 1.0]`. Stops are kept sorted by `position` after every call, so the order in which you append them does not matter — a `.stop(0.7, 100.0)` after `.stop(1.0, 40.0)` lands in the right slot. Code that relied on insertion order to identify segments will see the sorted-by-time order instead.
- `.easing(fn)` — default easing for all segments
- `.segment_easing(index, fn)` — override easing for segment `index` (0 = first-to-second stop). Out-of-range indices are silently ignored in release builds (preserving the panic-free guarantee for runtime code) and trigger a `debug_assert!` panic in debug builds (v0.19.1) so builder-order mistakes — calling `segment_easing(2, ...)` before three stops have been added — surface during development.
- `.loop_mode(mode)` — set loop behavior
- `.on_complete(fn)` — callback when done
- `.reset(tick)` / `.reset_at(time)` — start/restart
- `.value(tick) -> f64` / `.value_at(time) -> f64` — sample current value
- `.is_done() -> bool` — completion check (always false for looping modes)

### Sequence

Chain multiple tween segments end-to-end into a single timeline.

<!-- slt-check: {"name": "an_sequence", "features": [], "context": "ui"} -->
```rust
use slt::anim::{Sequence, LoopMode, ease_linear, ease_out_quad, ease_in_cubic};

let mut seq = Sequence::new()
    .then(0.0, 100.0, 30, ease_out_quad)   // slide right
    .then(100.0, 100.0, 10, ease_linear)   // pause
    .then(100.0, 0.0, 20, ease_in_cubic)   // slide back
    .loop_mode(LoopMode::Repeat);

seq.reset(ui.tick());
let x = seq.value(ui.tick());
ui.text("->").ml(x as u32);
```

Key methods:
- `Sequence::new()` — constructor
- `.then(from, to, duration_ticks, easing)` — append a segment
- `.then_over(from, to, duration, easing)` — append a segment lasting a `Duration` (one sequence uses `then` or `then_over`, not both)
- `.loop_mode(mode)` — set loop behavior
- `.on_complete(fn)` — callback when done
- `.reset(tick)` / `.reset_at(time)` — start/restart
- `.value(tick) -> f64` / `.value_at(time) -> f64` — sample current value
- `.is_done() -> bool` — completion check

### Stagger

Apply the same tween to N items with a fixed delay between each start.

<!-- slt-check: {"name": "an_stagger", "features": [], "context": "ui"} -->
```rust
use slt::anim::{Stagger, LoopMode, ease_out_quad};

let items = vec!["Alpha", "Beta", "Gamma", "Delta"];
let mut stagger = Stagger::new(0.0, 1.0, 20)
    .easing(ease_out_quad)
    .delay(5)
    .items(items.len())
    .loop_mode(LoopMode::Once);

stagger.reset(ui.tick());

for (i, label) in items.iter().enumerate() {
    let opacity = stagger.value(ui.tick(), i);
    let gray = (255.0 * opacity) as u8;
    ui.text(*label).fg(Color::Rgb(gray, gray, gray));
}
```

Key methods:
- `Stagger::new(from, to, duration_ticks)` / `Stagger::over(from, to, duration)` — constructor
- `.easing(fn)` — easing for each item's tween
- `.delay(ticks)` / `.delay_for(duration)` — gap between consecutive item starts
- `.items(count)` — set item count (inferred from usage if not set)
- `.loop_mode(mode)` — set loop behavior
- `.on_complete(fn)` — callback when done
- `.reset(tick)` / `.reset_at(time)` — start/restart
- `.value(tick, item_index) -> f64` / `.value_at(time, item_index) -> f64` — sample value for a specific item
- `.is_done() -> bool` — true if the most recently sampled item finished
- `.is_all_done(tick, item_count) -> bool` (`.is_all_done_at(time, item_count)` for a `Duration` stagger) — true once **every** item has finished, computed from pure tick arithmetic (v0.19.1). Use this when you need a single completion signal that does not depend on which item happened to be sampled last. With `LoopMode::Repeat` / `PingPong` it only reports `true` for the first cycle (loops re-enter after completion).

## Easing functions

All easing functions have signature `fn(f64) -> f64`, mapping `[0, 1]` to `[0, 1]`.

| Function | Curve | Use case |
|----------|-------|----------|
| `ease_linear` | Constant rate | Default, mechanical motion |
| `ease_in_quad` | Slow start | Accelerating elements |
| `ease_out_quad` | Slow end | Decelerating, natural stops |
| `ease_in_out_quad` | Slow both ends | Smooth transitions |
| `ease_in_cubic` | Slower start | Stronger acceleration |
| `ease_out_cubic` | Slower end | Stronger deceleration |
| `ease_in_out_cubic` | Slower both ends | Emphasis on middle speed |
| `ease_out_elastic` | Overshoot + oscillate | Attention-grabbing, playful |
| `ease_out_bounce` | Bouncing ball | Landing, drop effects |

Helper: `lerp(a, b, t)` — linear interpolation, not clamped. Apply easing to `t` before calling.

<!-- slt-check: {"name": "an_lerp", "features": [], "context": "ui"} -->
```rust
use slt::anim::{lerp, ease_out_quad};

let t = ease_out_quad(0.5);
let value = lerp(0.0, 100.0, t); // ~75.0
ui.text(format!("{value:.1}"));
```

## LoopMode

Controls what happens when an animation reaches its end.

| Mode | Behavior |
|------|----------|
| `LoopMode::Once` | Play once, hold at final value. `is_done()` returns `true`. |
| `LoopMode::Repeat` | Restart from the beginning each cycle. |
| `LoopMode::PingPong` | Alternate forward and backward each cycle. |

Applies to `Keyframes`, `Sequence`, and `Stagger`. `Tween` always plays once (use `Sequence` with `LoopMode::Repeat` for looping tweens). `Spring` has no loop mode -- it settles naturally.

## Common patterns

### Fade-in on mount

<!-- slt-check: {"name": "an_fade_in", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::anim::ease_out_quad;
use slt::{Color, Context, Tween};

fn main() -> std::io::Result<()> {
    let mut fade = Tween::new(0.0, 1.0, 30).easing(ease_out_quad);
    let mut started = false;

    slt::run(|ui: &mut Context| {
        if !started {
            fade.reset(ui.tick());
            started = true;
        }
        let alpha = fade.value(ui.tick());
        let g = (255.0 * alpha) as u8;
        ui.text("Welcome").fg(Color::Rgb(g, g, g));
    })
}
```

### Button hover spring

<!-- slt-check: {"name": "an_hover_spring", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::{Context, MouseMode, RunConfig, Spring};

fn main() -> std::io::Result<()> {
    let mut spring = Spring::new(0.0, 0.3, 0.8);

    // Hover needs every pointer move: MouseMode::Hover (clicks work by default).
    let config = RunConfig::default().mouse_mode(MouseMode::Hover);
    slt::run_with(config, |ui: &mut Context| {
        let btn = ui.button("Click me").show();
        spring.set_target(if btn.hovered { 2.0 } else { 0.0 });
        spring.tick();

        let pad = spring.value() as u32;
        ui.text(">>").ml(pad);
    })
}
```

### Staggered list entry

<!-- slt-check: {"name": "an_staggered_list", "features": ["crossterm"], "context": "module"} -->
```rust
use slt::anim::ease_out_cubic;
use slt::{Color, Context, Stagger};

fn main() -> std::io::Result<()> {
    let items = vec!["One", "Two", "Three", "Four", "Five"];
    let mut stagger = Stagger::new(0.0, 1.0, 15)
        .easing(ease_out_cubic)
        .delay(3)
        .items(items.len());

    let mut started = false;

    slt::run(|ui: &mut Context| {
        if !started {
            stagger.reset(ui.tick());
            started = true;
        }
        for (i, item) in items.iter().enumerate() {
            let t = stagger.value(ui.tick(), i);
            let brightness = (255.0 * t) as u8;
            ui.text(*item).fg(Color::Rgb(brightness, brightness, brightness));
        }
    })
}
```

### Loading sequence (multi-phase)

<!-- slt-check: {"name": "an_loading_keyframes", "features": [], "context": "ui", "setup": "use slt::anim::ease_in_out_quad;"} -->
```rust
let mut loading = Keyframes::new(120)
    .stop(0.0, 0.0)     // idle
    .stop(0.25, 100.0)  // fill bar
    .stop(0.5, 100.0)   // hold
    .stop(0.75, 0.0)    // reset
    .stop(1.0, 0.0)     // idle
    .easing(ease_in_out_quad)
    .loop_mode(LoopMode::Repeat);

loading.reset(ui.tick());
let pct = loading.value(ui.tick());
ui.text(format!("[{:>3.0}%]", pct));
```

### Chained transitions

<!-- slt-check: {"name": "an_chained", "features": [], "context": "ui", "setup": "use slt::anim::{ease_in_cubic, ease_linear, ease_out_quad};"} -->
```rust
let mut chain = Sequence::new()
    .then(0.0, 50.0, 20, ease_out_quad)    // move to center
    .then(50.0, 50.0, 30, ease_linear)     // hold
    .then(50.0, 100.0, 20, ease_in_cubic); // move to end

chain.reset(ui.tick());
let pos = chain.value(ui.tick()) as u32;
ui.text("->").ml(pos);
```

## API quick reference

### Tween

| | |
|---|---|
| Constructor | `Tween::new(from, to, duration_ticks)`, `Tween::over(from, to, duration)` |
| Builder | `.easing(fn)`, `.on_complete(fn)` |
| Control | `.reset(tick)`, `.reset_at(time)` |
| Sample | `.value(tick) -> f64`, `.value_at(time) -> f64` |
| Done | `.is_done() -> bool` |

### Spring

| | |
|---|---|
| Constructor | `Spring::new(initial, stiffness, damping)` |
| Builder | `.on_settle(fn)` |
| Control | `.set_target(value)`, `.tick()`, `.tick_at(time)` |
| Sample | `.value() -> f64` |
| Done | `.is_settled() -> bool` |

### Keyframes

| | |
|---|---|
| Constructor | `Keyframes::new(duration_ticks)`, `Keyframes::over(duration)` |
| Builder | `.stop(pos, val)`, `.easing(fn)`, `.segment_easing(idx, fn)`, `.loop_mode(mode)`, `.on_complete(fn)` |
| Control | `.reset(tick)`, `.reset_at(time)` |
| Sample | `.value(tick) -> f64`, `.value_at(time) -> f64` |
| Done | `.is_done() -> bool` |

### Sequence

| | |
|---|---|
| Constructor | `Sequence::new()` |
| Builder | `.then(from, to, ticks, easing)` or `.then_over(from, to, duration, easing)`, `.loop_mode(mode)`, `.on_complete(fn)` |
| Control | `.reset(tick)`, `.reset_at(time)` |
| Sample | `.value(tick) -> f64`, `.value_at(time) -> f64` |
| Done | `.is_done() -> bool` |

### Stagger

| | |
|---|---|
| Constructor | `Stagger::new(from, to, duration_ticks)`, `Stagger::over(from, to, duration)` |
| Builder | `.easing(fn)`, `.delay(ticks)` or `.delay_for(duration)`, `.items(count)`, `.loop_mode(mode)`, `.on_complete(fn)` |
| Control | `.reset(tick)`, `.reset_at(time)` |
| Sample | `.value(tick, item_index) -> f64`, `.value_at(time, item_index) -> f64` |
| Done | `.is_done() -> bool` (last-sampled item), `.is_all_done(tick, item_count) -> bool` / `.is_all_done_at(time, item_count) -> bool` (every item) |

## Related docs

- [Patterns guide](03-patterns.md) -- common composition patterns
- [Widget guide](../reference/widgets.md) -- widget catalog and usage
