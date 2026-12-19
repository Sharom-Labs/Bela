//! Panic safety of the per-thread state.
//!
//! A Rust panic is a bug, but the bindings catch it (as `PanicException`)
//! and the engine must stay usable afterwards. Two kinds of per-thread
//! state could outlive the computation the panic cut short:
//!
//! - nesting counters and scoped flags, which restore themselves with an
//!   [`OnDrop`] guard (so also while a panic unwinds), and
//! - the slots that hold an error until the result reaches the caller
//!   (`raise_eval`, `defer_error`, ...). The panic is the error that
//!   reaches the caller, so [`recover_after_panic`] empties them; without
//!   it the next, unrelated call would raise the stale error.

/// Runs a closure when dropped: at the end of a scope, and when a panic
/// unwinds through it.
pub struct OnDrop<F: FnMut()>(pub F);

impl<F: FnMut()> Drop for OnDrop<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Empty this thread's pending-error slots. Called by the bindings' panic
/// hook, on the panicking thread, before the panic unwinds; it never
/// panics itself (a slot that is borrowed is left alone).
pub fn recover_after_panic() {
    crate::build::clear_pending_errors();
}

/// Panic in the middle of a computation, with errors pending and nested
/// levels entered: for the bindings' tests that a caught panic leaves the
/// engine usable.
#[doc(hidden)]
pub fn panic_for_testing() {
    let _ = crate::recursion::nested(|| {
        crate::build::defer_error(crate::Error::Type("stale deferred error".into()));
        crate::build::func::raise_eval(crate::Error::Type("stale eval error".into()));
        panic!("panic_for_testing");
    });
}

#[cfg(test)]
#[path = "unwind/tests.rs"]
mod tests;
