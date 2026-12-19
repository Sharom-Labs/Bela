//! bela addition (not in SymPy): a working-precision ceiling for internal
//! numerical probes.
//!
//! `evalf_add` raises its working precision until the sum is accurate to
//! the target, by as much as the cancellation demands in one step. Probing
//! an antiderivative at a large point can meet `1 - erf(x**2)` with
//! `x**2 = 192`, whose value `~1e-16016` takes ~53000 bits to resolve and
//! minutes of `gamma` evaluation (`integrate(erfc(x**2), x)`). The Meijer-G
//! branch check only needs values to ~1e-10 relative to `max(1, |value|)`,
//! so it evaluates under a ceiling: past it, the sum is returned
//! inaccurate and the caller told to discard the value. Unset (the
//! default), evaluation is exactly SymPy's.

use std::cell::Cell;

thread_local! {
    /// The ceiling on `evalf_add`'s working precision, in bits, and whether
    /// an evaluation has reached it.
    static CEILING: Cell<Option<(i64, bool)>> = const { Cell::new(None) };
}

/// Run `f` with `evalf_add`'s working precision capped at `bits`: its
/// value, and whether the cap was reached (the value is then inaccurate).
pub fn with_precision_ceiling<T>(bits: i64, f: impl FnOnce() -> T) -> (T, bool) {
    struct Restore(Option<(i64, bool)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CEILING.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(CEILING.with(|c| c.replace(Some((bits, false)))));
    let value = f();
    let hit = CEILING.with(|c| c.get().is_some_and(|(_, hit)| hit));
    (value, hit)
}

/// Whether working precision `prec` passes the current ceiling (and if so,
/// record that it was reached).
#[doc(hidden)]
pub fn past_precision_ceiling(prec: i64) -> bool {
    CEILING.with(|c| match c.get() {
        Some((cap, _)) if prec > cap => {
            c.set(Some((cap, true)));
            true
        }
        _ => false,
    })
}
