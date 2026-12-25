//! A deterministic limit on the work of a computation.
//!
//! The algebra [`charge`]s what it does (levels of guarded recursion, products
//! of polynomial coefficients), inside [`limited`] only: elsewhere a charge is
//! one relaxed load. A count and not a time, so whether a computation fits is
//! the same on every machine and under any load; the computation runs on the
//! calling thread, so it doesn't depend on the number of threads either.
//!
//! Once the limit is reached [`stop`] stays true until the scope ends, and the
//! caller of [`limited`] is told, so nothing computed after that is used.
//!
//! The host's check for an interrupt ([`install_poll`]) runs every so often in
//! a scope, and ends its work when the user stopped it. [`watched`] is a scope
//! for that alone.
use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The open scopes of all threads.
static SCOPES: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// The work left to this thread's innermost scope.
    static LEFT: Cell<Option<u64>> = const { Cell::new(None) };
    /// How often this thread's open scopes stopped something.
    static STOPS: Cell<u64> = const { Cell::new(0) };
    /// The calls of [`stop`] until the host is asked again.
    static UNTIL_POLL: Cell<u32> = const { Cell::new(POLL) };
}

/// The host is asked once in so many calls of [`stop`].
const POLL: u32 = 1024;

thread_local! {
    /// Whether [`leave_if_stopped`] may unwind, to [`leaving`].
    static LEAVES: Cell<bool> = const { Cell::new(false) };
}

/// What [`leave_if_stopped`] unwinds with.
struct Stopped;

/// For a long step of arithmetic, which has no way to fail: once the user
/// stopped the computation, unwind to [`leaving`]. Elsewhere it does nothing.
#[inline(always)]
pub fn leave_if_stopped() {
    if SCOPES.load(Relaxed) != 0 {
        leave();
    }
}

#[cold]
#[inline(never)]
fn leave() {
    if LEAVES.get() && INTERRUPTED.get().is_some_and(|interrupted| interrupted()) {
        std::panic::resume_unwind(Box::new(Stopped));
    }
}

/// Run `f`, where [`leave_if_stopped`] may end it: `None` if it did.
pub fn leaving<T>(f: impl FnOnce() -> T) -> Option<T> {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            LEAVES.set(self.0);
        }
    }
    let _restore = Restore(LEAVES.replace(true));
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => Some(value),
        Err(payload) if payload.is::<Stopped>() => None,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

static INTERRUPTED: OnceLock<fn() -> bool> = OnceLock::new();

/// Install the check whether the user stopped the computation (idempotent).
/// Once it has returned true it must do so until the scopes have ended.
pub fn install_poll(interrupted: fn() -> bool) {
    let _ = INTERRUPTED.set(interrupted);
}

/// Count `units` of work.
#[inline(always)]
pub fn charge(units: usize) {
    if SCOPES.load(Relaxed) != 0 {
        spend(units as u64);
    }
}

/// [`charge`] for units that take some time to find out themselves.
#[inline(always)]
pub fn charge_with(units: impl FnOnce() -> usize) {
    if SCOPES.load(Relaxed) != 0 {
        spend(units() as u64);
    }
}

#[cold]
#[inline(never)]
fn spend(units: u64) {
    if let Some(left) = LEFT.get() {
        LEFT.set(Some(left.saturating_sub(units)));
    }
}

/// Whether the work is used up, so that the caller must fail.
#[inline(always)]
pub fn stop() -> bool {
    SCOPES.load(Relaxed) != 0 && used_up()
}

/// [`stop`] before a step that takes long itself: the host is asked at once.
#[inline(always)]
pub fn stop_now() -> bool {
    SCOPES.load(Relaxed) != 0 && {
        UNTIL_POLL.set(0);
        used_up()
    }
}

#[cold]
#[inline(never)]
fn used_up() -> bool {
    if LEFT.get().is_none() {
        return false;
    }
    let until = UNTIL_POLL.get();
    UNTIL_POLL.set(if until == 0 { POLL } else { until - 1 });
    if until == 0 && INTERRUPTED.get().is_some_and(|interrupted| interrupted()) {
        LEFT.set(Some(0));
    }
    let stopped = LEFT.get() == Some(0);
    if stopped {
        STOPS.set(STOPS.get() + 1);
    }
    stopped
}

/// How often something was stopped in this thread's open scopes. What was
/// computed while this changed was cut short and must not be remembered.
#[inline]
pub fn stops() -> u64 {
    if SCOPES.load(Relaxed) == 0 {
        0
    } else {
        STOPS.get()
    }
}

/// Run `f` with at most `limit` units of work (a scope inside another spends
/// that one's too). Returns also the work done, or `None` when it was more.
pub fn limited<T>(limit: u64, f: impl FnOnce() -> T) -> (T, Option<u64>) {
    scope(limit, Some(1), f)
}

/// Run `f` without a limit of its own, but so that the user can stop it.
pub fn watched<T>(f: impl FnOnce() -> T) -> T {
    // Parallel regions have their own check while the caller waits.
    scope(u64::MAX, None, f).0
}

fn scope<T>(limit: u64, threads: Option<usize>, f: impl FnOnce() -> T) -> (T, Option<u64>) {
    struct Scope {
        outer: Option<u64>,
        start: u64,
        threads: Option<Option<usize>>,
    }
    impl Drop for Scope {
        fn drop(&mut self) {
            let used = self.start - LEFT.get().unwrap_or(0);
            LEFT.set(self.outer.map(|left| left - used));
            if self.outer.is_none() {
                STOPS.set(0);
                UNTIL_POLL.set(POLL);
            }
            if let Some(threads) = self.threads {
                crate::set_thread_override(threads);
            }
            SCOPES.fetch_sub(1, Relaxed);
        }
    }
    let outer = LEFT.get();
    let start = outer.map_or(limit, |left| left.min(limit));
    LEFT.set(Some(start));
    SCOPES.fetch_add(1, Relaxed);
    let _scope = Scope {
        outer,
        start,
        threads: threads.map(|n| crate::set_thread_override(Some(n))),
    };
    let result = f();
    let left = LEFT.get().unwrap_or(0);
    (result, (left > 0).then_some(start - left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_count_and_nest() {
        charge(5);
        assert!(!stop());
        let (_, used) = limited(10, || charge(4));
        assert_eq!(used, Some(4));
        let ((inner, after), outer) = limited(10, || {
            let (_, inner) = limited(3, || charge(7));
            assert!(!stop());
            (inner, limited(100, || charge(6)).1)
        });
        assert_eq!(inner, None);
        assert_eq!(after, Some(6));
        assert_eq!(outer, Some(9));
    }

    #[test]
    fn a_used_up_scope_stays_so_until_it_ends() {
        let (_, used) = limited(2, || {
            assert_eq!(stops(), 0);
            charge(3);
            assert!(stop() && stop());
            assert_eq!(stops(), 2);
        });
        assert_eq!(used, None);
        assert!(!stop());
        assert_eq!(stops(), 0);
    }
}
