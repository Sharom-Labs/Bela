//! Deferred evaluation errors and process-wide numeric error policy.

use super::*;

/// Private channel metadata, not an Error-message convention: a user Runtime
/// error with the same text must retain its ordinary take/clear behavior.
struct Deferred {
    error: Error,
    missing_owner: bool,
}

thread_local! {
    /// An error raised during evaluation (SymPy raises it from inside
    /// `eval`), which construction can't return: reported when the result
    /// reaches the caller (see [`take_deferred_error`]).
    static DEFERRED_ERROR: std::cell::RefCell<Option<Deferred>> = const { std::cell::RefCell::new(None) };
}

/// Record an error raised during evaluation; the first one is kept.
pub fn defer_error(e: Error) {
    defer(e, false);
}

pub(crate) fn defer_missing_owner(e: Error) {
    defer(e, true);
}

fn defer(e: Error, missing_owner: bool) {
    bela_mp::mpf::note_error_pending();
    let mut incoming = Some(Deferred {
        error: e,
        missing_owner,
    });
    let mut numeric = bela_mp::mpf::take_arithmetic_error().map(|e| Deferred {
        error: Error::from(e),
        missing_owner: false,
    });
    DEFERRED_ERROR.with(|d| {
        let mut d = d.borrow_mut();
        if d.is_none() {
            *d = numeric.take().or_else(|| incoming.take());
        }
    });
    // Drop unused host payloads only after releasing the slot's borrow:
    // their finalizers may re-enter the engine.
}

/// Whether an error is deferred (see [`defer_error`]).
#[inline]
pub fn deferred_error_pending() -> bool {
    DEFERRED_ERROR.with(|d| d.borrow().is_some()) || bela_mp::mpf::arithmetic_error_pending()
}

/// Take the error raised during the last evaluations, if any (for
/// example `Mod(x, 0)` raises `ZeroDivisionError` in SymPy). Missing-owner
/// configuration errors are retained until [`take_pending_error`], so a trial
/// algorithm cannot discard one as an ordinary failed mathematical attempt.
pub fn take_deferred_error() -> Option<Error> {
    let numeric = bela_mp::mpf::take_arithmetic_error();
    DEFERRED_ERROR
        .with(|d| {
            let mut slot = d.borrow_mut();
            match slot.as_ref() {
                Some(pending) if pending.missing_owner => Some(pending.error.clone()),
                _ => slot.take().map(|pending| pending.error),
            }
        })
        .or_else(|| numeric.map(Into::into))
}

/// Drain the error channels at an external result boundary. Function
/// evaluation errors must also escape operations other than Function.new.
/// Keep the separate internal slots for algorithms that catch trial errors.
pub fn take_pending_error() -> Option<Error> {
    // Every slot is empty unless one was filled since the last drain.
    if !bela_mp::mpf::error_maybe_pending() {
        return None;
    }
    let numeric = bela_mp::mpf::take_arithmetic_error();
    let deferred = DEFERRED_ERROR
        .with(|d| d.borrow_mut().take().map(|pending| pending.error))
        .or_else(|| numeric.map(Into::into));
    let evaluation = func::take_eval_error();
    bela_mp::mpf::clear_error_maybe_pending();
    deferred.or(evaluation)
}

/// Internal algorithms may catch trial errors, but must retain a missing-owner
/// diagnostic for the external boundary. Normal mathematical errors keep their
/// established take/clear behavior.
#[inline]
pub(crate) fn take_algorithm_error() -> Option<Error> {
    if !bela_mp::mpf::error_maybe_pending() {
        return None;
    }
    take_missing_hook_error().or_else(take_pending_error)
}

/// Clone only an uninstalled-hook diagnostic at a checked arithmetic boundary.
/// Other deferred errors retain their established external-boundary behavior.
/// The missing-owner slot is retained until the external pending-error drain.
pub(crate) fn take_missing_hook_error() -> Option<Error> {
    DEFERRED_ERROR.with(|slot| {
        let error = slot.borrow();
        error
            .as_ref()
            .filter(|pending| pending.missing_owner)
            .map(|pending| pending.error.clone())
    })
}

/// Whether the scoped state of the build modules is at its default: no
/// `equals` random stream or `max_terms` error in force (a parallel region
/// started otherwise runs serially, see `crate::par`; the stats
/// integration hints are a subsystem's, see `crate::ext::lifecycle`).
pub(crate) fn scoped_state_at_default() -> bool {
    true // Residual scoped state is checked by its registered lifecycle.
}

/// Whether any slot holds an error until the result reaches the caller
/// (a parallel task that leaves one is re-run serially, see `crate::par`).
pub(crate) fn errors_pending() -> bool {
    deferred_error_pending()
        || func::eval_error_pending()
        || matching::match_error_slot().with(|s| s.borrow().is_some())
        || evalf::unsupported_slot().with(|s| s.borrow().is_some())
}

/// Empty every slot that holds an error until the result reaches the
/// caller (see [`crate::unwind::recover_after_panic`]). Never panics.
pub(crate) fn clear_pending_errors() {
    fn clear<T>(slot: &'static std::thread::LocalKey<std::cell::RefCell<Option<T>>>) {
        // `try_with`: the thread may be exiting; `try_borrow_mut`: a slot
        // borrowed when the panic struck is left as it is.
        let _ = slot.try_with(|s| s.try_borrow_mut().map(|mut s| s.take()));
    }
    let _ = bela_mp::mpf::take_arithmetic_error();
    clear(&DEFERRED_ERROR);
    clear(func::eval_error_slot());
    clear(matching::match_error_slot());
    clear(evalf::unsupported_slot());
}

/// SymPy's `_errdict["divide"]` (`seterr`): whether `0/0` of rational
/// numbers raises instead of giving `nan`.
static DIVIDE_RAISES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `seterr(divide=raises)`.
pub fn set_divide_raises(raises: bool) {
    DIVIDE_RAISES.store(raises, std::sync::atomic::Ordering::Relaxed);
}

/// Whether `0/0` raises (see [`set_divide_raises`]).
pub fn divide_raises() -> bool {
    DIVIDE_RAISES.load(std::sync::atomic::Ordering::Relaxed)
}
