//! The counting global allocator shared by the allocation tests (#515).
//!
//! A test file includes it with
//!
//! ```ignore
//! #[path = "support/counting_alloc.rs"]
//! mod counting_alloc;
//! ```
//!
//! and the module installs [`CountingAllocator`] as that test binary's
//! global allocator. Including the module is what turns counting on, so a
//! test can never read counters that nothing updates. Every allocation in the
//! binary pays for the bookkeeping, which is why only allocation tests include
//! it and other tests are not merged into their binaries.
//!
//! Two kinds of counter:
//!
//! - **Per thread.** [`measure`] reports the allocation calls and bytes the
//!   calling thread made while a closure ran. Other threads (sibling tests,
//!   the test harness) never reach these counters, so a measurement is exact
//!   however the harness schedules the tests around it.
//! - **Process-wide.** [`live_bytes`] (allocated and not yet freed),
//!   [`requested_bytes`] (the sum of every request) and [`PeakProbe`] (the
//!   highest `live_bytes` reached while it runs) see every thread. Tests that
//!   read them serialise themselves or run with `--test-threads=1`.
//!
//! The counting rules are the same for both. `alloc`, `alloc_zeroed` and
//! `realloc` each count as one allocation call. A reallocation is charged
//! its whole new size in [`Cost::bytes`] and [`requested_bytes`], because a
//! growing buffer may be copied whole, but only what it grew by in
//! [`Cost::grown_bytes`]. `dealloc` only lowers `live_bytes`.

// Each test binary uses a different part of this module.
#![allow(dead_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::Relaxed};

/// Forwards to [`System`] and counts every allocation.
pub struct CountingAllocator;

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

/// Bytes allocated and not yet freed, by every thread.
static LIVE: AtomicIsize = AtomicIsize::new(0);
/// Bytes requested by every thread since the process started.
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
/// Highest `LIVE` seen while a [`PeakProbe`] runs.
static PEAK: AtomicIsize = AtomicIsize::new(0);
static TRACK_PEAK: AtomicBool = AtomicBool::new(false);

thread_local! {
    // Const-initialised and without destructors, so the allocator can update
    // them on every allocation without allocating itself.
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static BYTES: Cell<usize> = const { Cell::new(0) };
    static GROWN: Cell<usize> = const { Cell::new(0) };
}

fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>, by: usize) {
    // `try_with` fails only during thread teardown, when nothing measures.
    let _ = counter.try_with(|count| count.set(count.get().wrapping_add(by)));
}

fn record(requested: usize, grown: usize, live_change: isize) {
    let live = LIVE.fetch_add(live_change, Relaxed) + live_change;
    REQUESTED.fetch_add(requested, Relaxed);
    if TRACK_PEAK.load(Relaxed) {
        PEAK.fetch_max(live, Relaxed);
    }
    bump(&ALLOCS, 1);
    bump(&BYTES, requested);
    bump(&GROWN, grown);
}

// SAFETY: every method forwards to `System` with the caller's arguments; the
// only addition is atomic and thread-local counter updates, which never
// allocate.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: same contract as the caller's.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            record(layout.size(), layout.size(), layout.size() as isize);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: same contract as the caller's.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            record(layout.size(), layout.size(), layout.size() as isize);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: same contract as the caller's.
        let next = unsafe { System.realloc(ptr, layout, new_size) };
        if !next.is_null() {
            record(
                new_size,
                new_size.saturating_sub(layout.size()),
                new_size as isize - layout.size() as isize,
            );
        }
        next
    }
}

/// Heap traffic of one [`measure`]d closure on the calling thread.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cost {
    /// Allocation calls: `alloc`, `alloc_zeroed` and `realloc`.
    pub allocs: usize,
    /// Bytes requested: an allocation's size, or a reallocation's whole new
    /// size.
    pub bytes: usize,
    /// Bytes added: an allocation's size, or what a reallocation grew by.
    pub grown_bytes: usize,
}

fn thread_totals() -> Cost {
    Cost {
        allocs: ALLOCS.with(Cell::get),
        bytes: BYTES.with(Cell::get),
        grown_bytes: GROWN.with(Cell::get),
    }
}

/// Run `f` and return its result with the allocations the calling thread
/// made while it ran. Measurements nest: an outer one includes an inner one.
pub fn measure<R>(f: impl FnOnce() -> R) -> (R, Cost) {
    let before = thread_totals();
    let result = f();
    let after = thread_totals();
    let cost = Cost {
        allocs: after.allocs.wrapping_sub(before.allocs),
        bytes: after.bytes.wrapping_sub(before.bytes),
        grown_bytes: after.grown_bytes.wrapping_sub(before.grown_bytes),
    };
    (result, cost)
}

/// Bytes currently allocated by the whole process (allocated minus freed).
pub fn live_bytes() -> isize {
    LIVE.load(Relaxed)
}

/// Bytes requested by the whole process since it started.
pub fn requested_bytes() -> usize {
    REQUESTED.load(Relaxed)
}

/// What the process allocated between [`PeakProbe::start`] and
/// [`PeakProbe::finish`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeakUse {
    /// Highest live bytes reached above the starting point.
    pub peak: usize,
    /// Live bytes still held above the starting point.
    pub retained: usize,
}

/// Tracks the highest [`live_bytes`] of the whole process while it runs.
/// One probe at a time: the peak is process-wide.
pub struct PeakProbe {
    base: isize,
}

impl PeakProbe {
    /// Start tracking from the current live bytes.
    pub fn start() -> Self {
        let base = live_bytes();
        PEAK.store(base, Relaxed);
        TRACK_PEAK.store(true, Relaxed);
        Self { base }
    }

    /// Stop tracking and report the peak and the retained bytes, both above
    /// the starting point.
    pub fn finish(self) -> PeakUse {
        TRACK_PEAK.store(false, Relaxed);
        let above = |bytes: isize| usize::try_from(bytes - self.base).unwrap_or(0);
        PeakUse {
            peak: above(PEAK.load(Relaxed)),
            retained: above(live_bytes()),
        }
    }
}
