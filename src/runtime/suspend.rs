//! Ctrl+Z suspend / resume handling for native Unix sessions.
//!
//! Every suspend runs on the run-loop thread, between frames. Ctrl+Z typed at
//! the terminal arrives as a key (raw mode turns `ISIG` off). A `SIGTSTP`
//! sent from outside (`kill -TSTP`, a job-control shell) is caught by the
//! `slt-suspend` thread, which only records the request and wakes the input
//! wait; the run loop then tears the session down, stops, and re-enters it
//! when continued (#513). Writing the teardown from the signal thread let the
//! run loop paint one more frame onto the primary screen in between.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::terminal;

/// A `SIGTSTP` the run loop has not handled yet (#513).
static SUSPEND_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Record an external `SIGTSTP` and wake the run loop's input wait.
fn request_suspend() {
    SUSPEND_REQUESTED.store(true, Ordering::SeqCst);
    crate::event::reply::interrupt_poll();
}

/// Take a pending external suspend request. The run loop calls this after
/// each input wait and suspends when it returns `true`.
pub(super) fn take_suspend_request() -> bool {
    SUSPEND_REQUESTED.swap(false, Ordering::SeqCst)
}

/// Keeps `SIGTSTP` stopping the process when no run loop is handling it.
///
/// `signal-hook` never restores a signal's original disposition. Once any
/// action has been registered the process-level handler stays installed, and
/// with no action left it does nothing. Without this, the first run loop to
/// finish left the rest of the program unable to be suspended: `kill -TSTP`,
/// or Ctrl+Z once the terminal was back in cooked mode, was silently ignored.
///
/// A permanent conditional action performs the default stop whenever no run
/// loop is handling suspend itself.
#[cfg(all(feature = "crossterm", unix))]
struct DefaultStop {
    /// Run loops currently handling suspend.
    active: usize,
    /// Shared with the signal action: perform the default stop while set.
    emulate: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

#[cfg(all(feature = "crossterm", unix))]
static DEFAULT_STOP: std::sync::Mutex<DefaultStop> = std::sync::Mutex::new(DefaultStop {
    active: 0,
    emulate: None,
});

/// A run loop starts handling suspend: the default stop is switched off.
#[cfg(all(feature = "crossterm", unix))]
fn enter_suspend_scope() -> io::Result<()> {
    use std::sync::Arc;

    let mut state = DEFAULT_STOP
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let flag = if let Some(flag) = &state.emulate {
        Arc::clone(flag)
    } else {
        let flag = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register_conditional_default(
            signal_hook::consts::SIGTSTP,
            Arc::clone(&flag),
        )?;
        state.emulate = Some(Arc::clone(&flag));
        flag
    };
    state.active += 1;
    flag.store(false, Ordering::SeqCst);
    Ok(())
}

/// A run loop stops handling suspend. When it was the last one, `SIGTSTP`
/// goes back to stopping the process.
#[cfg(all(feature = "crossterm", unix))]
fn leave_suspend_scope() {
    let mut state = DEFAULT_STOP
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.active = state.active.saturating_sub(1);
    if state.active == 0
        && let Some(flag) = &state.emulate
    {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Whether `SIGTSTP` currently performs the default stop (tests).
#[cfg(all(test, feature = "crossterm", unix))]
pub(super) fn default_stop_enabled() -> Option<bool> {
    DEFAULT_STOP
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .emulate
        .as_ref()
        .map(|flag| flag.load(std::sync::atomic::Ordering::SeqCst))
}

/// RAII guard owning the unix `SIGTSTP` handler thread for the duration of a
/// run loop (issue #263).
///
/// Dropping the guard closes the `signal-hook` registration so the background
/// thread breaks out of `Signals::forever()` and is joined, then hands
/// `SIGTSTP` back to its default stop (see [`DefaultStop`]). A request the
/// loop did not reach before it ended is dropped with it: the session is
/// being torn down anyway.
#[cfg(all(feature = "crossterm", unix))]
pub(super) struct SuspendGuard {
    handle: signal_hook::iterator::Handle,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(all(feature = "crossterm", unix))]
impl Drop for SuspendGuard {
    fn drop(&mut self) {
        // Closing the handle wakes `Signals::forever()` so the thread returns.
        self.handle.close();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        leave_suspend_scope();
    }
}

/// Install the unix job-control suspend handler for one run loop.
///
/// Spawns a `signal-hook` background thread that turns each `SIGTSTP` into a
/// request for the run loop ([`take_suspend_request`]) and wakes its input
/// wait. The run loop performs the suspend itself through
/// [`suspend_current_session`], exactly as for a typed Ctrl+Z, so no frame
/// can be written between the teardown and the stop (#513). Uses only
/// signal-hook's safe API, preserving `#![forbid(unsafe_code)]`. Returns the
/// guard that owns the thread; dropping it stops the thread and restores the
/// default stop.
#[cfg(all(feature = "crossterm", unix))]
pub(super) fn install_suspend_handler() -> io::Result<SuspendGuard> {
    use signal_hook::consts::SIGTSTP;
    use signal_hook::iterator::Signals;

    enter_suspend_scope()?;
    // A request left over from an earlier run loop is not this one's.
    SUSPEND_REQUESTED.store(false, Ordering::SeqCst);
    let mut signals = match Signals::new([SIGTSTP]) {
        Ok(signals) => signals,
        Err(error) => {
            leave_suspend_scope();
            return Err(error);
        }
    };
    let handle = signals.handle();
    let spawned = std::thread::Builder::new()
        .name("slt-suspend".to_string())
        .spawn(move || {
            // Never touch the terminal here: the run loop may be writing a
            // frame. Repeated signals before the loop gets to it coalesce
            // into one suspend.
            for signal in &mut signals {
                if signal == SIGTSTP {
                    request_suspend();
                }
            }
        });
    let thread = match spawned {
        Ok(thread) => thread,
        Err(error) => {
            handle.close();
            leave_suspend_scope();
            return Err(error);
        }
    };

    Ok(SuspendGuard {
        handle,
        thread: Some(thread),
    })
}

/// Suspend the session from the run-loop thread: restore the terminal, stop
/// the process, and re-enter the session (flagging a full redraw) once it is
/// continued. Used for a typed Ctrl+Z and for an external `SIGTSTP` alike.
#[cfg(all(feature = "crossterm", unix))]
pub(super) fn suspend_current_session(snapshot: terminal::SessionSnapshot) -> io::Result<()> {
    terminal::suspend_to_shell(&snapshot);
    // A `SIGTSTP` that arrived up to here is satisfied by this stop.
    SUSPEND_REQUESTED.store(false, Ordering::SeqCst);
    let result = signal_hook::low_level::emulate_default_handler(signal_hook::consts::SIGTSTP);
    terminal::resume_from_shell(&snapshot);
    result?;
    Ok(())
}

/// Consume the pending full-redraw request raised by a resume and, if set,
/// clear + repaint the whole frame (issue #263).
///
/// Called at the top of each run-loop iteration. No-op on non-unix builds.
/// Returns whether a repaint was requested, so an idle-skipping loop renders
/// the frame (#490).
#[cfg(all(feature = "crossterm", unix))]
pub(super) fn drain_resume_redraw(
    handle_resize: &mut impl FnMut() -> io::Result<()>,
) -> io::Result<bool> {
    if terminal::NEEDS_FULL_REDRAW.swap(false, Ordering::SeqCst) {
        handle_resize()?;
        return Ok(true);
    }
    Ok(false)
}
