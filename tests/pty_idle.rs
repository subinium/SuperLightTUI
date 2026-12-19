//! Idle frame skipping (#490) through a real PTY.
//!
//! Spawns this test binary as a PTY child (driven by
//! `tests/support/idle_pty.py`) and checks that `RunConfig::idle_redraw(false)`
//! renders nothing while idle, keeps animations ticking, wakes promptly for
//! keys, resizes and async messages, and still shows a delayed tooltip with
//! no further input. The `#[ignore]`d `idle_cpu_report` records the idle CPU,
//! output bytes and frame counts quoted in docs/internals/performance.md.
//!
//! "Nothing rendered" and "kept ticking" are asserted on frame counts and on
//! the bytes between two markers the child prints, never on how many frames
//! fit into a wall-clock window: a slow or busy host stretches every window.
//! The assertions that still read a clock are latency bounds (key, resize and
//! message wake-up) and the lower bound on the tooltip delay.

#![cfg(all(unix, feature = "crossterm"))]

use std::io::Write;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use slt::{Border, Context, MouseMode, RunConfig, SpinnerState, Tween};

const CHILD: &str = "idle_pty_child";

/// Printed at the start of the second frame: the first paint is behind it.
const SETTLED: &str = "SLT_IDLE_SETTLED";
/// Printed by the frame that ends the run, before that frame is flushed.
const WAKE: &str = "SLT_IDLE_WAKE";
/// What `marker` writes around a name.
const MARKER_PREFIX: &str = "\x1b]777;";
const MARKER_SUFFIX: &str = "\x07";
/// Ends a child whose loop stopped ticking, so the test fails on its own
/// assertion instead of on the driver timeout.
const WATCHDOG: Duration = Duration::from_secs(10);

/// Write an OSC the driver finds by byte offset. What the terminal received
/// between two markers is then known without comparing clocks.
fn marker(name: &str) {
    print!("{MARKER_PREFIX}{name}{MARKER_SUFFIX}");
    std::io::stdout().flush().unwrap();
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// A static 200x60-class dashboard: bordered panels and a 40-row table.
fn dashboard(ui: &mut Context) {
    ui.bordered(Border::Rounded)
        .title("Idle dashboard")
        .grow(1)
        .col(|ui| {
            ui.row(|ui| {
                for index in 0..4u32 {
                    ui.bordered(Border::Single).grow(1).col(|ui| {
                        ui.text(format!("Metric {index}")).bold();
                        ui.text(format!("{} req/s", 1000 + index * 37));
                    });
                }
            });
            for row in 0..40u32 {
                ui.row(|ui| {
                    ui.text(format!("service-{row:02}"));
                    ui.spacer();
                    ui.text(format!("{:>9}", row * 1234));
                    ui.text(" healthy");
                });
            }
        });
}

#[test]
fn idle_pty_child() {
    let Ok(case) = std::env::var("SLT_IDLE_CASE") else {
        return;
    };
    let skip = env_u64("SLT_IDLE_SKIP", 1) == 1;
    let tick = Duration::from_millis(env_u64("SLT_IDLE_TICK_MS", 16));
    let quit_after = Duration::from_millis(env_u64("SLT_IDLE_QUIT_MS", 2000));
    // Quit after this many frames instead of waiting for the timer (0 = off).
    let quit_frames = env_u64("SLT_IDLE_QUIT_FRAMES", 0) as usize;
    let frame_budget_spent = |frames: &[f64]| quit_frames > 0 && frames.len() >= quit_frames;
    let config = RunConfig::default()
        .idle_redraw(!skip)
        .tick_rate(tick)
        .handle_suspend(false);
    let start = Instant::now();
    let mut frames: Vec<f64> = Vec::new();
    let mut extra = json!({});
    match case.as_str() {
        // Static content; quits on `q`, after the frame budget, or when the
        // scheduler timer fires.
        "static" | "keys" => {
            let mut keys: Vec<f64> = Vec::new();
            let mut sizes: Vec<(u32, u32)> = Vec::new();
            slt::run_with(config, |ui| {
                frames.push(ms(start));
                if frames.len() == 2 {
                    marker(SETTLED);
                }
                if ui.key('a') {
                    keys.push(ms(start));
                }
                if sizes.last() != Some(&(ui.width(), ui.height())) {
                    sizes.push((ui.width(), ui.height()));
                }
                // A key changes the screen, so its frame writes bytes: an
                // unchanged frame writes none (#513).
                ui.text(format!("keys: {}", keys.len()));
                dashboard(ui);
                if ui.key('q') || frame_budget_spent(&frames) || ui.schedule("quit", quit_after) {
                    marker(WAKE);
                    ui.quit();
                }
            })
            .unwrap();
            extra = json!({"keys": keys, "sizes": sizes});
        }
        // A 60-tick tween, then a spinner on its own for `SPINNER_FRAMES`
        // more frames, each has to keep the loop ticking with no input. Both
        // phases end on a frame count; the quit timer only starts once the
        // spinner is gone, so the quiet phase after it has a known length
        // however long the animation took.
        "animation" => {
            const SPINNER_FRAMES: u64 = 30;
            let spinner = SpinnerState::dots();
            let mut tween = Tween::new(0.0, 100.0, 60);
            let mut tween_done_tick = None;
            let mut quiet_from = None;
            let mut timed_out = false;
            slt::run_with(config, |ui| {
                frames.push(ms(start));
                let value = tween.value(ui.tick());
                ui.text(format!("tween {value:.0}"));
                if tween.is_done() && tween_done_tick.is_none() {
                    tween_done_tick = Some(ui.tick());
                }
                if tween_done_tick.is_none_or(|done| ui.tick() < done + SPINNER_FRAMES) {
                    ui.spinner(&spinner);
                } else {
                    quiet_from.get_or_insert(frames.len());
                    if ui.schedule("quit", quit_after) {
                        ui.quit();
                    }
                }
                if ui.schedule("watchdog", WATCHDOG) {
                    timed_out = true;
                    ui.quit();
                }
            })
            .unwrap();
            extra = json!({
                "tween_done_tick": tween_done_tick,
                "quiet_frames": quiet_from.map(|from| frames.len() - from),
                "timed_out": timed_out,
            });
        }
        // The app itself asks for every frame. The content never changes, so
        // `request_frame` is the only thing that can keep the loop going.
        "request" => {
            let mut timed_out = false;
            slt::run_with(config, |ui| {
                frames.push(ms(start));
                ui.text("requesting frames");
                ui.request_frame();
                if frame_budget_spent(&frames) {
                    ui.quit();
                }
                if ui.schedule("quit", quit_after) {
                    timed_out = true;
                    ui.quit();
                }
            })
            .unwrap();
            extra = json!({"timed_out": timed_out});
        }
        // Hovering a button shows its tooltip after the delay, with no input.
        "tooltip" => {
            let config = config
                .mouse_mode(MouseMode::Hover)
                .tooltip_delay(Duration::from_millis(300));
            slt::run_with(config, |ui| {
                frames.push(ms(start));
                let _ = ui.button("HOVERME");
                ui.tooltip("TIPTEXT");
                if ui.schedule("quit", quit_after) {
                    marker(WAKE);
                    ui.quit();
                }
            })
            .unwrap();
        }
        #[cfg(feature = "async")]
        "async" => {
            extra = async_case(config, start, &mut frames, quit_after);
        }
        other => panic!("unknown case {other}"),
    }
    println!(
        "SLT_RESULT {}",
        json!({"frames": frames, "extra": extra, "skip": skip})
    );
}

/// `SLT_IDLE_MESSAGES` (default 20) messages, one every 50 ms from 0.5 s;
/// each records its delivery latency. The run ends once every message has
/// arrived, or at `quit_after` (with no messages, or as a watchdog).
///
/// The sender's 50 ms pauses are runtime timers. Up to 0.26 the render loop
/// woke the runtime's thread every few milliseconds, which kept them on time;
/// without that, a host that coalesces timers (GitHub's macOS runners) runs
/// them late, so the run must not end at a fixed time that the last message
/// has to beat. What is asserted is the delivery latency, which starts at the
/// send.
#[cfg(feature = "async")]
fn async_case(
    config: RunConfig,
    start: Instant,
    frames: &mut Vec<f64>,
    quit_after: Duration,
) -> Value {
    use std::sync::{Arc, Mutex};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let expected = env_u64("SLT_IDLE_MESSAGES", 20) as usize;
    let latencies = Arc::new(Mutex::new(Vec::<f64>::new()));
    let frame_times = Arc::new(Mutex::new(Vec::<f64>::new()));
    let timed_out = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut frames_before_messages = 0;
    // When each message was sent, in ms since start: shows a late sender.
    let mut sent_at = Vec::new();
    runtime.block_on(async {
        let (seen, times) = (Arc::clone(&latencies), Arc::clone(&frame_times));
        let timer_fired = Arc::clone(&timed_out);
        let run = slt::run_async_with::<Instant>(config, move |ui, messages| {
            times.lock().unwrap().push(ms(start));
            let mut seen = seen.lock().unwrap();
            for sent in messages.drain(..) {
                seen.push(sent.elapsed().as_secs_f64() * 1000.0);
            }
            let all_arrived = expected > 0 && seen.len() >= expected;
            drop(seen);
            dashboard(ui);
            if all_arrived {
                ui.quit();
            }
            if ui.schedule("quit", quit_after) {
                timer_fired.store(true, std::sync::atomic::Ordering::Relaxed);
                ui.quit();
            }
        })
        .unwrap();
        let sender = run.sender();
        tokio::time::sleep(Duration::from_millis(500)).await;
        frames_before_messages = frame_times.lock().unwrap().len();
        for _ in 0..expected {
            sent_at.push(ms(start));
            // A closed loop (the watchdog fired) leaves `count` short, which
            // the test reports with `sent_at`.
            if sender.send(Instant::now()).await.is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // The last message or the quit timer ends the loop; dropping the
        // last sender first would end it early through the disconnect path.
        let joined = run.join().await;
        drop(sender);
        joined.unwrap();
    });
    frames.extend(frame_times.lock().unwrap().iter().copied());
    let mut sorted = latencies.lock().unwrap().clone();
    sorted.sort_by(f64::total_cmp);
    let pick = |q: f64| {
        let last = sorted.len().saturating_sub(1) as f64;
        sorted
            .get((last * q).round() as usize)
            .copied()
            .unwrap_or(0.0)
    };
    json!({
        "frames_before_messages": frames_before_messages,
        "timed_out": timed_out.load(std::sync::atomic::Ordering::Relaxed),
        "sent_at_ms": sent_at,
        "count": sorted.len(),
        "p50_ms": pick(0.5),
        "p95_ms": pick(0.95),
        "max_ms": sorted.last().copied().unwrap_or(0.0),
    })
}

struct Run {
    report: Value,
}

impl Run {
    fn result(&self) -> &Value {
        &self.report["result"]
    }

    fn frames(&self) -> Vec<f64> {
        self.result()["frames"]
            .as_array()
            .expect("frames")
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect()
    }

    /// Byte offset of the first occurrence of a watched string in the output.
    fn offset(&self, watch: &str) -> u64 {
        self.report["offsets"][watch]
            .as_u64()
            .unwrap_or_else(|| panic!("{watch} never reached the terminal: {}", self.report))
    }

    /// Bytes the terminal received after the `from` marker and before `to`.
    fn bytes_between_markers(&self, from: &str, to: &str) -> u64 {
        let after_from = self.offset(from) + (from.len() + MARKER_SUFFIX.len()) as u64;
        let before_to = self.offset(to) - MARKER_PREFIX.len() as u64;
        before_to - after_from
    }

    /// Output bytes the terminal received between two driver times (seconds).
    fn bytes_between(&self, from: f64, to: f64) -> u64 {
        self.report["chunks"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|chunk| {
                let at = chunk[0].as_f64()?;
                (at >= from && at < to).then(|| chunk[1].as_u64().unwrap())
            })
            .sum()
    }

    /// First output chunk at or after `from` (seconds).
    fn first_output_after(&self, from: f64) -> Option<f64> {
        self.report["chunks"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|chunk| chunk[0].as_f64())
            .find(|at| *at >= from)
    }

    fn action_time(&self, index: usize) -> f64 {
        self.report["actions"][index][0]
            .as_f64()
            .expect("action ran")
    }
}

fn drive(case: &str, size: (u16, u16), env: &[(&str, &str)], script: Value, watch: &[&str]) -> Run {
    let mut command = std::process::Command::new("python3");
    command
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/support/idle_pty.py"
        ))
        .arg(std::env::current_exe().unwrap())
        .arg(CHILD)
        .arg(case)
        .arg(size.0.to_string())
        .arg(size.1.to_string())
        .arg("90")
        .arg(script.to_string())
        .args(watch);
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("driver report");
    assert_eq!(report["status"], 0, "child failed: {report}");
    assert!(report["result"].is_object(), "no child result: {report}");
    Run { report }
}

#[test]
fn idle_skip_renders_nothing_while_idle() {
    let run = drive(
        "static",
        (80, 24),
        &[("SLT_IDLE_QUIT_MS", "2500")],
        json!([]),
        &[SETTLED, WAKE],
    );
    // The startup frame, its follow-up, and the frame the quit timer wakes
    // (the run ending at all proves that wake: nothing else can end it). A
    // loop that redrew on every 16 ms tick would render about 150 frames in
    // those 2.5 s, so the count does not depend on how fast the host is.
    let frames = run.frames();
    assert!(
        (2..=4).contains(&frames.len()),
        "idle frames rendered: {frames:?}"
    );
    // Everything the terminal received from the first paint to the wake-up:
    // the frames in between changed nothing, so nothing at all.
    let idle_bytes = run.bytes_between_markers(SETTLED, WAKE);
    // #513: not even the synchronized-output pair (BSU/ESU) of an empty diff.
    assert_eq!(idle_bytes, 0, "bytes written while idle: {}", run.report);
}

#[test]
fn default_config_still_redraws_every_tick() {
    // The run ends after 60 frames of unchanged content, about one second at
    // the 16 ms tick. The timer is the failure bound: an idle-skipping loop
    // would sit at three frames until it fires.
    let run = drive(
        "static",
        (80, 24),
        &[
            ("SLT_IDLE_SKIP", "0"),
            ("SLT_IDLE_QUIT_FRAMES", "60"),
            ("SLT_IDLE_QUIT_MS", "4000"),
        ],
        json!([]),
        &[SETTLED, WAKE],
    );
    let frames = run.frames().len();
    assert!(
        frames >= 60,
        "default config stopped redrawing: {frames} frames in 4 s"
    );
    // #513: the redrawn frames change nothing, so they write nothing, not
    // even the synchronized-output pair: an idle frame is free.
    assert_eq!(
        run.bytes_between_markers(SETTLED, WAKE),
        0,
        "unchanged frames wrote bytes: {}",
        run.report
    );
}

#[test]
fn idle_skip_keeps_animations_and_requests_ticking() {
    let run = drive(
        "animation",
        (80, 24),
        &[("SLT_IDLE_QUIT_MS", "700")],
        json!([]),
        &[],
    );
    let extra = &run.result()["extra"];
    // The tween needs 60 frames nothing but itself asked for, and the spinner
    // 30 more after it. A loop that stalled in either phase never reaches the
    // quiet phase and is ended by the watchdog instead.
    assert_eq!(extra["timed_out"], false, "animation stalled: {extra}");
    assert!(
        extra["tween_done_tick"]
            .as_u64()
            .is_some_and(|tick| tick >= 60),
        "tween: {extra}"
    );
    // Spinner gone, tween finished: the loop goes quiet for the 700 ms until
    // the quit timer. Still ticking, it would render about 40 more frames
    // instead of the spinner's follow-up and the timer's frame.
    let quiet = extra["quiet_frames"].as_u64();
    assert!(
        quiet.is_some_and(|frames| frames <= 3),
        "loop kept rendering after the animation: {extra}"
    );

    // 60 frames of unchanged content, each one asked for by the frame before.
    let run = drive(
        "request",
        (80, 24),
        &[("SLT_IDLE_QUIT_FRAMES", "60"), ("SLT_IDLE_QUIT_MS", "4000")],
        json!([]),
        &[],
    );
    let frames = run.frames().len();
    assert!(
        run.result()["extra"]["timed_out"] == false && frames >= 60,
        "request_frame stopped ticking: {frames} frames in 4 s"
    );
}

#[test]
fn idle_skip_wakes_for_keys_and_resize_within_a_tick() {
    let run = drive(
        "keys",
        (80, 24),
        &[("SLT_IDLE_QUIT_MS", "10000")],
        json!([
            {"at": 1.0, "write": "a"},
            {"at": 1.6, "resize": [100, 30]},
            {"at": 2.2, "write": "q"}
        ]),
        &[],
    );
    let key_sent = run.action_time(0);
    let resized = run.action_time(1);
    let key_echo = run.first_output_after(key_sent).expect("key frame");
    let resize_echo = run.first_output_after(resized).expect("resize frame");
    let key_latency = key_echo - key_sent;
    let resize_latency = resize_echo - resized;
    eprintln!("key->bytes {key_latency:.4}s, resize->bytes {resize_latency:.4}s");
    assert!(key_latency < 0.1, "key latency {key_latency:.3}s");
    assert!(resize_latency < 0.1, "resize latency {resize_latency:.3}s");
    assert_eq!(
        run.result()["extra"]["keys"].as_array().unwrap().len(),
        1,
        "{}",
        run.result()
    );
    let sizes = run.result()["extra"]["sizes"].as_array().unwrap();
    assert_eq!(sizes.last().unwrap(), &json!([100, 30]), "{sizes:?}");
    // Quiet between the key's follow-up frames and the resize.
    assert_eq!(run.bytes_between(key_sent + 0.2, resized), 0);
}

#[test]
fn idle_skip_shows_tooltip_after_delay_without_input() {
    // Button at row 1; SGR motion report (button 35 = no button held).
    let run = drive(
        "tooltip",
        (60, 12),
        &[("SLT_IDLE_QUIT_MS", "1600")],
        json!([{"at": 0.5, "write": "\u{1b}[<35;3;1M"}]),
        &["TIPTEXT", WAKE],
    );
    let hovered = run.action_time(0);
    let shown = run.report["seen"]["TIPTEXT"]
        .as_f64()
        .unwrap_or_else(|| panic!("tooltip never shown: {}", run.report));
    let after = shown - hovered;
    eprintln!("tooltip shown {after:.3}s after hover (delay 0.300s)");
    // A lower bound cannot be missed by a slow host: delays only add to it.
    assert!(after >= 0.28, "tooltip ignored the delay: {after:.3}s");
    // The tooltip must come from a frame the delay itself woke, not ride on
    // the frame the quit timer wakes 1.6 s in: it reaches the terminal before
    // that frame starts.
    assert!(
        run.offset("TIPTEXT") < run.offset(WAKE),
        "tooltip waited for the next unrelated frame ({after:.3}s after hover): {}",
        run.report
    );
}

/// A message sent while the loop is idle wakes it at once, not at the next
/// tick. The tick is 1 s, so a message that waited for it would arrive about
/// 500 ms late on average; correct delivery takes a few milliseconds. The
/// 250 ms bound separates the two by a wide margin on a loaded runner, where
/// a 16 ms tick (2 ms apart from the old 20 ms bound) did not.
#[cfg(feature = "async")]
#[test]
fn idle_skip_delivers_async_messages_promptly() {
    let mut p95 = Vec::new();
    for skip in ["0", "1"] {
        let run = drive(
            "async",
            (80, 24),
            // The run ends at the last message; the timer is a watchdog.
            &[
                ("SLT_IDLE_SKIP", skip),
                ("SLT_IDLE_TICK_MS", "1000"),
                ("SLT_IDLE_QUIT_MS", &WATCHDOG.as_millis().to_string()),
            ],
            json!([]),
            &[],
        );
        let extra = &run.result()["extra"];
        assert_eq!(extra["count"], 20, "{extra}");
        let value = extra["p95_ms"].as_f64().unwrap();
        eprintln!(
            "idle_redraw={} async p95 {value:.2} ms {extra}",
            skip == "0"
        );
        p95.push(value);
        if skip == "1" {
            // Message frames only: by the first message, half a second in,
            // at most the startup frame and its follow-up have been rendered
            // (a 60 Hz cadence would be at about 30).
            let before = extra["frames_before_messages"].as_u64();
            assert!(
                before.is_some_and(|frames| frames <= 3),
                "frames before the first message: {extra}"
            );
        }
    }
    assert!(p95[1] < 250.0, "skip-mode message p95 {:.2} ms", p95[1]);
}

/// Idle CPU, output bytes and frames over 30 s at 200x60 (docs/internals/performance.md,
/// #414). Run with `cargo test --release --all-features --test pty_idle
/// idle_cpu_report -- --ignored --nocapture`; `SLT_IDLE_REPORT_SECS` changes
/// the window and `SLT_IDLE_REPORT_CASE=static|async` runs one case.
#[test]
#[ignore = "30 s per configuration; manual measurement"]
fn idle_cpu_report() {
    let secs = env_u64("SLT_IDLE_REPORT_SECS", 30);
    let quit = (secs * 1000).to_string();
    let configs = [
        ("static", "0", "16"),
        ("static", "1", "16"),
        ("static", "0", "1000"),
        ("static", "1", "1000"),
        #[cfg(feature = "async")]
        ("async", "0", "16"),
        #[cfg(feature = "async")]
        ("async", "1", "16"),
    ];
    let only = std::env::var("SLT_IDLE_REPORT_CASE").ok();
    for (case, skip, tick) in configs {
        if only.as_deref().is_some_and(|only| only != case) {
            continue;
        }
        let run = drive(
            case,
            (200, 60),
            &[
                ("SLT_IDLE_SKIP", skip),
                ("SLT_IDLE_TICK_MS", tick),
                ("SLT_IDLE_QUIT_MS", quit.as_str()),
                ("SLT_IDLE_MESSAGES", "0"),
            ],
            json!([]),
            &[],
        );
        let wall = run.report["wall"].as_f64().unwrap();
        let cpu = run.report["cpu"].as_f64().unwrap();
        let frames = run.frames().len();
        let start = run.report["chunks"][0][0].as_f64().unwrap();
        let idle_bytes = run.bytes_between(start + 1.0, start + secs as f64 - 0.5);
        let idle_secs = secs as f64 - 1.5;
        println!(
            "{case} idle_redraw={} tick={tick}ms wall={wall:.1}s cpu={cpu:.3}s ({:.2}% of a core) \
             frames={frames} ({:.1}/s) total_bytes={} idle_bytes/s={:.1}",
            skip == "0",
            cpu / wall * 100.0,
            frames as f64 / wall,
            run.report["bytes"],
            idle_bytes as f64 / idle_secs,
        );
    }
}
