//! A deterministic limit on the work of a computation.
//!
//! The algebra [`charge`]s what it does (levels of guarded recursion, products
//! of polynomial coefficients), inside [`limited`] only: elsewhere a charge is
//! one relaxed load. A count and not a time, so whether a computation fits is
//! the same on every machine and under any load; the computation runs on the
//! calling thread, so it doesn't depend on the number of threads either.
//!
//! Once the limit is reached [`stop`] stays true until the scope ends, and
//! [`limited`] has no value for its caller, so nothing computed after that is
//! used.
//!
//! The host's check for an interrupt ([`install_poll`]) runs every so often in
//! [`stop`]. Once the user stopped the computation, that is like a limit that is
//! reached, until [`resume`]; no scope is needed for it.
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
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
        resume_unwind(Box::new(Stopped));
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
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => Some(value),
        Err(payload) if payload.is::<Stopped>() => None,
        Err(payload) => resume_unwind(payload),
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
    let until = UNTIL_POLL.get();
    UNTIL_POLL.set(if until == 0 { POLL } else { until - 1 });
    until == 0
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
    if HALTED.replace(false) {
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

/// Whether this thread's innermost scope has no work left. Unlike [`stop`] it
/// asks nobody.
pub fn at_limit() -> bool {
    LEFT.try_with(Cell::get).is_ok_and(|left| left == Some(0))
}

/// Whether this thread is in a scope of [`limited`].
pub fn is_limited() -> bool {
    LEFT.get().is_some()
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

thread_local! {
    /// How many times as much work as usual every limit allows.
    static ALLOWANCE: Cell<u32> = const { Cell::new(1) };
}

/// How many times as much work as usual a limit allows on this thread.
#[inline]
pub fn allowance() -> u32 {
    ALLOWANCE.get()
}

/// Set the [`allowance`] of this thread; the value before.
pub fn replace_allowance(times: u32) -> u32 {
    ALLOWANCE.replace(times)
}

/// No allowance raises a limit above this. An expression that grows without bound
/// uses gigabytes with so much work, so a limit also protects the memory.
pub const MOST_ALLOWED: u64 = 60_000_000;

/// `limit` times the [`allowance`], up to [`MOST_ALLOWED`]. A limit that is higher
/// by itself stays as it is.
fn raised(limit: u64) -> u64 {
    let most = limit.max(MOST_ALLOWED);
    limit.saturating_mul(u64::from(allowance())).min(most)
}

/// What the work `used` under the [`allowance`] is as a limit, which
/// [`limited`] multiplies by it again.
pub fn as_limit(used: u64) -> u64 {
    used.div_ceil(u64::from(allowance()))
}

/// Run `f`, in which every limit on work allows `times` as much, up to
/// [`MOST_ALLOWED`].
pub fn with_allowance<T>(times: u32, f: impl FnOnce() -> T) -> T {
    struct Restore(u32);
    impl Drop for Restore {
        fn drop(&mut self) {
            ALLOWANCE.set(self.0);
        }
    }
    let _restore = Restore(ALLOWANCE.replace(times));
    f()
}

/// Run `f` with at most `limit` units of work, more with an [`allowance`] (a scope
/// inside another spends that one's too). Returns its value and the work done, or
/// `None` when it was more. The values that stand in for what was not computed can
/// contradict each other, so a panic after the limit is the same.
pub fn limited<T>(limit: u64, f: impl FnOnce() -> T) -> Option<(T, u64)> {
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
    let limit = raised(limit);
    let outer = LEFT.get();
    let start = outer.map_or(limit, |left| left.min(limit));
    LEFT.set(Some(start));
    SCOPES.fetch_add(1, Relaxed);
    let _scope = Scope {
        outer,
        start,
        threads: crate::set_thread_override(Some(1)),
    };
    let result = catch_unwind(AssertUnwindSafe(f));
    let left = LEFT.get().unwrap_or(0);
    match result {
        Ok(value) => (left > 0).then(|| (value, start - left)),
        Err(payload) if left > 0 || payload.is::<Stopped>() => resume_unwind(payload),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work<T>(limit: u64, f: impl FnOnce() -> T) -> Option<u64> {
        limited(limit, f).map(|(_, used)| used)
    }

    #[test]
    fn scopes_count_and_nest() {
        charge(5);
        assert!(!stop());
        assert_eq!(work(10, || charge(4)), Some(4));
        let used = work(10, || {
            assert_eq!(work(3, || charge(7)), None);
            assert!(!stop());
            assert_eq!(work(100, || charge(6)), Some(6));
        });
        assert_eq!(used, Some(9));
    }

    #[test]
    fn an_allowance_multiplies_the_limits_inside() {
        assert_eq!(with_allowance(10, || work(3, || charge(20))), Some(20));
        assert_eq!(work(3, || charge(20)), None);
        // The scope around it stays the limit.
        let used = work(5, || with_allowance(10, || work(3, || charge(20))));
        assert_eq!(used, None);
    }

    #[test]
    fn an_allowance_keeps_the_limit_for_memory() {
        let work = |limit, units| with_allowance(30, || work(limit, || charge(units)));
        let most = MOST_ALLOWED as usize;
        assert_eq!(work(50_000_000, most - 1), Some(MOST_ALLOWED - 1));
        assert_eq!(work(50_000_000, most), None);
        // A higher limit isn't lowered.
        assert_eq!(work(2 * MOST_ALLOWED, most), Some(MOST_ALLOWED));
        assert_eq!(work(2 * MOST_ALLOWED, 2 * most), None);
    }

    #[test]
    fn work_under_an_allowance_is_not_multiplied_again() {
        assert_eq!(as_limit(90), 90);
        with_allowance(30, || {
            assert_eq!(as_limit(90), 3);
            assert_eq!(work(as_limit(90), || charge(89)), Some(89));
            assert_eq!(work(as_limit(90), || charge(90)), None);
        });
    }

    #[test]
    fn a_used_up_scope_stays_so_until_it_ends() {
        let used = work(2, || {
            assert_eq!(stops(), 0);
            charge(3);
            assert!(at_limit() && stop() && stop());
            assert_eq!(stops(), 2);
            panic!("stand-ins that contradict each other");
        });
        assert_eq!(used, None);
        assert!(!stop() && !at_limit());
        assert_eq!(stops(), 0);
    }

    #[test]
    #[should_panic(expected = "a fault")]
    fn a_panic_within_the_limit_goes_on() {
        limited(2, || panic!("a fault"));
    }
}
