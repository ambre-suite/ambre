//! The test seam of `PROSE-IO-112`: an engine error no input is known to
//! raise, struck at one step of the write. It never compiles outside a test.

use std::cell::Cell;

use ambre_bus::interop::Steps;
use ambre_core::Count;

thread_local! {
    /// The step the next import on this thread fails at, if any. Each
    /// test runs on a thread of its own, so no test arms another's.
    static AT: Cell<Option<Count<Steps>>> = const { Cell::new(None) };
}

/// Fail the write of the operation at `at`, counted from the first.
pub(in crate::logic) fn arm(at: Count<Steps>) {
    AT.with(|cell| cell.set(Some(at)));
}

/// Whether the write of the next operation, after `written` of them,
/// fails.
pub(in crate::logic) fn strikes(written: Count<Steps>) -> bool {
    AT.with(|cell| cell.get() == Some(written))
}

thread_local! {
    /// Whether the next import on this thread fails once its threads
    /// are written, before its suggestions.
    static AFTER_THREADS: Cell<bool> = const { Cell::new(false) };
}

/// Fail the next import once its threads are written.
pub(in crate::logic) fn arm_after_threads() {
    AFTER_THREADS.with(|cell| cell.set(true));
}

/// Whether the import fails once its threads are written.
pub(in crate::logic) fn strikes_after_threads() -> bool {
    AFTER_THREADS.with(Cell::get)
}
