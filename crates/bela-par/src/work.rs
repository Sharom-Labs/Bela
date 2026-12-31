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
//! [`stop`]. Once the user stopped the computation, that is like a limit that is
//! reached, until [`resume`]; no scope is needed for it.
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
    /// Whether the user stopped this thread's computation where no scope was
    /// open. That opened one without any work left.
    static HALTED: Cell<bool> = const { Cell::new(false) };
}

/// The host is asked once in so many calls of [`stop`]. Some callers do
/// milliseconds of work between two calls.
const POLL: u32 = 128;

thread_local! {
    /// Whether [`leave_if_stopped`] may unwind, to [`leaving`].
    static LEAVES: Cell<bool> = const { Cell::new(false) };
}

/// What [`leave_if_stopped`] unwinds with.
struct Stopped;

/// For a long step of arithmetic, which has no way to fail: once the user
/// stopped the computation, unwind to [`leaving`]. Elsewhere it does nothing.
#[cold]
#[inline(never)]
pub fn leave_if_stopped() {
    if LEAVES.get()
        && !std::thread::panicking()
        && INTERRUPTED.get().is_some_and(|interrupted| interrupted())
    {
        std::panic::resume_unwind(Box::new(Stopped));
    }
}

/// [`leave_if_stopped`] for one of many short steps.
#[inline]
pub fn leave_sometimes() {
    if count_down() {
        leave_if_stopped();
    }
}

/// Run `f`, such as a call of the host, without leaving it.
pub fn staying<T>(f: impl FnOnce() -> T) -> T {
    let _restore = Leaves(LEAVES.replace(false));
    f()
}

struct Leaves(bool);

impl Drop for Leaves {
    fn drop(&mut self) {
        LEAVES.set(self.0);
    }
}

/// Run `f`, where [`leave_if_stopped`] may end it: `None` if it did.
pub fn leaving<T>(f: impl FnOnce() -> T) -> Option<T> {
    let _restore = Leaves(LEAVES.replace(true));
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

/// Whether it is time to ask the host.
#[inline]
fn count_down() -> bool {
    UNTIL_POLL.with(tick)
}

#[inline]
fn tick(until: &Cell<u32>) -> bool {
    let left = until.get();
    until.set(if left == 0 { POLL } else { left - 1 });
    left == 0
}

/// A count of its own for a caller that has its thread-local at hand.
pub struct Countdown(Cell<u32>);

impl Countdown {
    pub const fn new() -> Self {
        Self(Cell::new(POLL))
    }

    /// Start again, as [`begin`] does.
    pub fn restart(&self) {
        self.0.set(POLL);
    }

    /// The computation was stopped: be due at every step until [`Self::restart`].
    pub fn stay_due(&self) {
        self.0.set(0);
    }

    /// Whether [`stop_now`] is due. In a scope [`stop`] is asked instead.
    #[inline]
    pub fn due(&self) -> bool {
        tick(&self.0)
    }
}

impl Default for Countdown {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether any thread has a scope open, where each step has to ask [`stop`].
#[inline]
pub fn scopes_open() -> bool {
    SCOPES.load(Relaxed) != 0
}

/// Whether the work is used up or the user stopped the computation, so that
/// the caller must fail.
#[inline]
pub fn stop() -> bool {
    if SCOPES.load(Relaxed) != 0 {
        return used_up();
    }
    count_down() && halted()
}

/// [`stop`] before a step that takes long itself: the host is asked at once.
#[inline]
pub fn stop_now() -> bool {
    UNTIL_POLL.set(0);
    stop()
}

/// Ask the host, outside of any scope of this thread.
#[cold]
#[inline(never)]
fn halted() -> bool {
    if !INTERRUPTED.get().is_some_and(|interrupted| interrupted()) {
        return false;
    }
    if crate::in_worker() {
        // The region ends for good. Until then the answer stays the same.
        UNTIL_POLL.set(0);
    } else {
        HALTED.set(true);
        LEFT.set(Some(0));
        STOPS.set(STOPS.get() + 1);
        SCOPES.fetch_add(1, Relaxed);
    }
    true
}

/// A computation begins: when it asks the host depends on its own steps only.
pub fn begin() {
    UNTIL_POLL.set(POLL);
}

/// The computation that the user stopped has ended: the next one may work.
pub fn resume() {
    if scopes_open() && HALTED.replace(false) {
        LEFT.set(None);
        STOPS.set(0);
        SCOPES.fetch_sub(1, Relaxed);
    }
}

#[cold]
#[inline(never)]
fn used_up() -> bool {
    if LEFT.get().is_none() {
        // The open scopes are other threads'.
        return count_down() && halted();
    }
    if count_down() && INTERRUPTED.get().is_some_and(|interrupted| interrupted()) {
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
    struct Scope {
        outer: Option<u64>,
        start: u64,
        threads: Option<usize>,
    }
    impl Drop for Scope {
        fn drop(&mut self) {
            let used = self.start - LEFT.get().unwrap_or(0);
            LEFT.set(self.outer.map(|left| left - used));
            if self.outer.is_none() {
                STOPS.set(0);
                UNTIL_POLL.set(POLL);
            }
            crate::set_thread_override(self.threads);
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
        threads: crate::set_thread_override(Some(1)),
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
