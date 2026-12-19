//! Issue #512: `file_picker` with `FilePickerState::background_scan(true)`
//! reads directories on a worker thread. The worker is slowed down with a
//! test hook that blocks it on a gate before it reads the directory.

use crate::widgets::{FilePickerScanStatus, FilePickerState};
use crate::{EventBuilder, KeyCode, TestBackend};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Long enough that a frame waiting for the gate would visibly be one that
/// blocked; the tests open every gate long before that.
const GATE_TIMEOUT: Duration = Duration::from_secs(10);

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "slt_file_picker_bg_{name}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn file(&self, name: &str) -> &Self {
        std::fs::write(self.0.join(name), b"data").expect("write temp file");
        self
    }

    fn dir(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(&path).expect("create temp subdir");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A gate the scan worker waits at before reading `slow`. Scans of other
/// directories pass straight through.
fn gated(slow: &Path) -> (impl Fn(&Path) + Send + Sync + 'static, Sender<()>) {
    let (open, wait): (Sender<()>, Receiver<()>) = channel();
    let wait = Mutex::new(wait);
    let slow = slow.to_path_buf();
    let hook = move |dir: &Path| {
        if dir == slow {
            let wait = wait.lock().expect("gate lock");
            let _ = wait.recv_timeout(GATE_TIMEOUT);
        }
    };
    (hook, open)
}

fn names(state: &FilePickerState) -> Vec<&str> {
    state
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

fn frame(tb: &mut TestBackend, state: &mut FilePickerState) {
    tb.render(|ui| {
        let _ = ui.file_picker(state);
    });
}

/// Render frames until the listing is current, as an idle loop polling on
/// its requested frames would.
fn render_until_ready(tb: &mut TestBackend, state: &mut FilePickerState) {
    let deadline = Instant::now() + GATE_TIMEOUT;
    while state.scan_status() != FilePickerScanStatus::Ready {
        assert!(Instant::now() < deadline, "background scan never finished");
        std::thread::sleep(Duration::from_millis(2));
        frame(tb, state);
    }
}

#[test]
fn background_scan_keeps_frames_running_while_a_slow_directory_loads() {
    let root = TempDir::new("slow");
    root.file("b.txt").file("a.txt");
    root.dir("sub");
    let (hook, open) = gated(&root.0);
    let mut state = FilePickerState::new(&root.0)
        .background_scan(true)
        .with_scan_hook(hook);
    let mut tb = TestBackend::new(40, 8);

    let started = Instant::now();
    frame(&mut tb, &mut state);
    frame(&mut tb, &mut state);
    assert!(
        started.elapsed() < GATE_TIMEOUT / 2,
        "a frame waited for the directory"
    );
    assert_eq!(state.scan_status(), FilePickerScanStatus::Pending);
    assert!(state.entries.is_empty());
    assert!(state.dirty);
    tb.assert_contains("(loading)");
    tb.assert_not_contains("(empty)");

    open.send(()).expect("open gate");
    render_until_ready(&mut tb, &mut state);
    assert_eq!(names(&state), ["sub", "a.txt", "b.txt"]);
    assert!(!state.dirty);
    tb.assert_contains("a.txt");
    tb.assert_not_contains("(loading)");
}

#[test]
fn background_scan_discards_the_result_for_a_directory_left_mid_scan() {
    let root = TempDir::new("left");
    root.file("top.txt");
    let slow = root.dir("slow");
    std::fs::write(slow.join("inner.txt"), b"data").expect("write file");
    let other = root.dir("other");
    std::fs::write(other.join("other.txt"), b"data").expect("write file");
    let (hook, open) = gated(&slow);
    let mut state = FilePickerState::new(&slow)
        .background_scan(true)
        .with_scan_hook(hook);
    let mut tb = TestBackend::new(40, 8);
    frame(&mut tb, &mut state);
    assert_eq!(state.scan_status(), FilePickerScanStatus::Pending);

    // Backspace leaves the directory while its scan is still waiting.
    tb.render_with_events(
        EventBuilder::new().key_code(KeyCode::Backspace).build(),
        0,
        1,
        |ui| {
            let _ = ui.file_picker(&mut state);
        },
    );
    assert_eq!(state.current_dir, root.0);
    render_until_ready(&mut tb, &mut state);
    assert_eq!(names(&state), ["other", "slow", "top.txt"]);

    // Assigning the fields directly, without `retry`, also leaves a scan.
    state.current_dir = slow.clone();
    state.dirty = true;
    frame(&mut tb, &mut state);
    assert_eq!(state.scan_status(), FilePickerScanStatus::Pending);
    state.current_dir = other.clone();
    render_until_ready(&mut tb, &mut state);
    assert_eq!(names(&state), ["other.txt"]);

    // Both scans of `slow` finish now; neither result is applied.
    open.send(()).expect("open gate");
    open.send(()).expect("open gate");
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(5));
        frame(&mut tb, &mut state);
    }
    assert_eq!(state.current_dir, other);
    assert_eq!(names(&state), ["other.txt"]);
    assert_eq!(state.scan_status(), FilePickerScanStatus::Ready);
    tb.assert_not_contains("inner.txt");
}

#[test]
fn background_scan_shows_the_stale_listing_while_the_same_directory_reloads() {
    let root = TempDir::new("stale");
    root.file("old.txt");
    let (hook, open) = gated(&root.0);
    let mut state = FilePickerState::new(&root.0)
        .background_scan(true)
        .with_scan_hook(hook);
    state.refresh();
    assert_eq!(names(&state), ["old.txt"]);

    root.file("new.txt");
    state.retry();
    let mut tb = TestBackend::new(40, 8);
    frame(&mut tb, &mut state);
    assert_eq!(state.scan_status(), FilePickerScanStatus::Stale);
    assert_eq!(names(&state), ["old.txt"]);
    tb.assert_contains("(stale; refresh pending)");
    tb.assert_contains("old.txt");

    open.send(()).expect("open gate");
    render_until_ready(&mut tb, &mut state);
    assert_eq!(names(&state), ["new.txt", "old.txt"]);
}

#[test]
fn synchronous_refresh_supersedes_a_background_scan() {
    let root = TempDir::new("sync");
    root.file("first.txt");
    let (hook, open) = gated(&root.0);
    let mut state = FilePickerState::new(&root.0)
        .background_scan(true)
        .with_scan_hook(hook);
    let mut tb = TestBackend::new(40, 8);
    frame(&mut tb, &mut state);
    assert_eq!(state.scan_status(), FilePickerScanStatus::Pending);

    // `try_refresh` keeps its synchronous contract in background mode.
    state.try_refresh().expect("synchronous scan");
    assert_eq!(state.scan_status(), FilePickerScanStatus::Ready);
    assert_eq!(names(&state), ["first.txt"]);

    // The superseded worker's listing (which would now include the second
    // file) is not applied.
    root.file("second.txt");
    open.send(()).expect("open gate");
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(5));
        frame(&mut tb, &mut state);
    }
    assert_eq!(names(&state), ["first.txt"]);
    assert!(!state.dirty);
}

#[test]
fn a_clone_shares_the_running_background_scan() {
    let root = TempDir::new("clone");
    root.file("shared.txt");
    let (hook, open) = gated(&root.0);
    let started = Arc::new(Mutex::new(0usize));
    let counter = Arc::clone(&started);
    let mut state = FilePickerState::new(&root.0)
        .background_scan(true)
        .with_scan_hook(move |dir| {
            *counter.lock().expect("counter lock") += 1;
            hook(dir);
        });
    let mut tb = TestBackend::new(40, 8);
    frame(&mut tb, &mut state);
    let mut copy = state.clone();
    open.send(()).expect("open gate");
    render_until_ready(&mut tb, &mut state);
    render_until_ready(&mut tb, &mut copy);
    assert_eq!(names(&state), ["shared.txt"]);
    assert_eq!(names(&copy), ["shared.txt"]);
    assert_eq!(
        *started.lock().expect("counter lock"),
        1,
        "one scan for both"
    );
}

#[test]
fn without_background_scan_the_first_frame_lists_the_directory() {
    let root = TempDir::new("sync_default");
    root.file("now.txt");
    let (hook, _open) = gated(&root.0);
    // The hook would block a worker; the default mode never starts one.
    let mut state = FilePickerState::new(&root.0).with_scan_hook(hook);
    let mut tb = TestBackend::new(40, 8);
    frame(&mut tb, &mut state);
    assert_eq!(state.scan_status(), FilePickerScanStatus::Ready);
    assert_eq!(names(&state), ["now.txt"]);
    tb.assert_contains("now.txt");
}
