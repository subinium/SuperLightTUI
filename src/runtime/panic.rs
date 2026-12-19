//! Panic hook installation and recoverable-panic scopes for terminal sessions.

#[cfg(feature = "crossterm")]
use crate::terminal;

#[cfg(feature = "crossterm")]
type PanicHook = Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Send + Sync + 'static>;

std::thread_local! {
    static RECOVERABLE_PANICS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TERMINAL_PANIC_OWNER: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct PanicScopeGuard(&'static std::thread::LocalKey<std::cell::Cell<usize>>);

impl PanicScopeGuard {
    fn enter(slot: &'static std::thread::LocalKey<std::cell::Cell<usize>>) -> Self {
        slot.with(|depth| depth.set(depth.get().saturating_add(1)));
        Self(slot)
    }
}

impl Drop for PanicScopeGuard {
    fn drop(&mut self) {
        self.0
            .with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

pub(crate) fn with_recoverable_panics<T>(f: impl FnOnce() -> T) -> T {
    let _scope = PanicScopeGuard::enter(&RECOVERABLE_PANICS);
    f()
}

pub(crate) fn catch_recoverable_unwind<T>(f: impl FnOnce() -> T) -> std::thread::Result<T> {
    with_recoverable_panics(|| std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)))
}

#[cfg(feature = "crossterm")]
pub(super) struct PanicHookState {
    pub(super) active_sessions: usize,
    pub(super) installed: bool,
    /// Shared so the dispatcher can run it without holding the state lock.
    pub(super) previous: Option<std::sync::Arc<PanicHook>>,
}

#[cfg(feature = "crossterm")]
pub(super) static PANIC_HOOK_STATE: std::sync::Mutex<PanicHookState> =
    std::sync::Mutex::new(PanicHookState {
        active_sessions: 0,
        installed: false,
        previous: None,
    });

/// Serializes installing and removing the dispatcher.
///
/// Kept apart from [`PANIC_HOOK_STATE`]: `take_hook` and `set_hook` wait for
/// a panic hook that is running on another thread, and that hook reads the
/// state. Holding the state across those calls would deadlock the two threads.
#[cfg(feature = "crossterm")]
static PANIC_HOOK_INSTALL: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(feature = "crossterm")]
fn panic_hook_state() -> std::sync::MutexGuard<'static, PanicHookState> {
    PANIC_HOOK_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(feature = "crossterm")]
pub(super) struct PanicHookGuard;

#[cfg(feature = "crossterm")]
impl Drop for PanicHookGuard {
    fn drop(&mut self) {
        // `take_hook` panics while the current thread is unwinding. In that
        // case the dispatcher remains installed but inactive and forwards
        // directly to the previous hook. A later normal session restores it.
        if std::thread::panicking() {
            let mut state = panic_hook_state();
            state.active_sessions = state.active_sessions.saturating_sub(1);
            return;
        }

        let _install = PANIC_HOOK_INSTALL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let uninstall = {
            let mut state = panic_hook_state();
            state.active_sessions = state.active_sessions.saturating_sub(1);
            state.active_sessions == 0 && state.installed
        };
        if !uninstall {
            return;
        }
        let dispatcher = std::panic::take_hook();
        drop(dispatcher);
        let previous = {
            let mut state = panic_hook_state();
            state.installed = false;
            state.previous.take()
        };
        if let Some(previous) = previous {
            std::panic::set_hook(match std::sync::Arc::try_unwrap(previous) {
                Ok(hook) => hook,
                // Still referenced by a dispatcher call; forward to it.
                Err(shared) => Box::new(move |panic_info| shared(panic_info)),
            });
        }
    }
}

#[expect(
    clippy::print_stderr,
    reason = "the panic hook reports to stderr after restoring the terminal"
)]
#[cfg(feature = "crossterm")]
fn slt_panic_hook(panic_info: &std::panic::PanicHookInfo<'_>) {
    if cfg!(panic = "unwind") && RECOVERABLE_PANICS.with(|depth| depth.get() > 0) {
        return;
    }
    let active = panic_hook_state().active_sessions > 0;
    let restored = active
        && (cfg!(panic = "abort") || TERMINAL_PANIC_OWNER.with(|depth| depth.get() > 0))
        && terminal::cleanup_after_panic();

    if restored {
        eprintln!("\n\x1b[1;31m━━━ SLT Panic ━━━\x1b[0m\n");
        if let Some(location) = panic_info.location() {
            eprintln!(
                "\x1b[90m{}:{}:{}\x1b[0m",
                location.file(),
                location.line(),
                location.column()
            );
        }
        if let Some(msg) = panic_info.payload().downcast_ref::<&str>() {
            eprintln!("\x1b[1m{msg}\x1b[0m");
        } else if let Some(msg) = panic_info.payload().downcast_ref::<String>() {
            eprintln!("\x1b[1m{msg}\x1b[0m");
        }
        eprintln!(
            "\n\x1b[90mTerminal state restored. Report bugs at https://github.com/subinium/SuperLightTUI/issues\x1b[0m\n"
        );
    }

    // The previous hook runs with the state unlocked: a hook that starts or
    // ends an SLT session of its own (a crash-report screen) locks it again.
    let previous = panic_hook_state().previous.clone();
    if let Some(previous) = previous {
        previous(panic_info);
    }
}

#[cfg(feature = "crossterm")]
pub(super) fn install_panic_hook() -> PanicHookGuard {
    // The hook cannot be replaced from a panicking thread, which is where a
    // session started by a panic hook runs. Such a session only counts
    // itself; the dispatcher, when installed, is already the active hook.
    if std::thread::panicking() {
        let mut state = panic_hook_state();
        state.active_sessions = state.active_sessions.saturating_add(1);
        return PanicHookGuard;
    }

    let _install = PANIC_HOOK_INSTALL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !panic_hook_state().installed {
        let previous = std::panic::take_hook();
        {
            let mut state = panic_hook_state();
            state.previous = Some(std::sync::Arc::new(previous));
            state.installed = true;
        }
        std::panic::set_hook(Box::new(slt_panic_hook));
    }
    let mut state = panic_hook_state();
    state.active_sessions = state.active_sessions.saturating_add(1);
    PanicHookGuard
}

#[cfg(feature = "crossterm")]
pub(super) fn with_session_panic_hook<T>(f: impl FnOnce() -> T) -> T {
    let guard = install_panic_hook();
    let owner = PanicScopeGuard::enter(&TERMINAL_PANIC_OWNER);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    drop(owner);
    drop(guard);
    match result {
        Ok(value) => value,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}
