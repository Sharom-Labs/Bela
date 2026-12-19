//! A certified finiteness test for numbers, from the complex ball evaluator
//! (`bela-ball-eval`, registered by the subsystems at install time).
//!
//! The assumptions leave the finiteness of many closed-form numbers open:
//! `log(z)` is finite only when `z` is nonzero, which they rarely decide
//! for a complex `z`. A finite complex enclosure of the whole number proves
//! it finite; anything else (an unsupported head, a branch cut or a pole
//! inside the enclosure) proves nothing.

use std::cell::Cell;
use std::sync::OnceLock;

use crate::expr::Expr;

/// The evaluator's test: `true` only when `e` (a number, no free symbols)
/// has a finite certified enclosure.
pub type CertifiedFiniteFn = fn(&Expr) -> bool;

static HOOK: OnceLock<CertifiedFiniteFn> = OnceLock::new();

thread_local! {
    /// The evaluator may consult the assumptions, which may come back here.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Register the certified finiteness test (the first registration wins).
pub fn register(f: CertifiedFiniteFn) {
    let _ = HOOK.set(f);
}

/// Whether `e` is certified finite. `false` means "not proved": nothing is
/// installed, the evaluator failed, or this is a nested call. Errors
/// deferred by the evaluator are discarded; errors already pending in the
/// caller are kept.
pub fn certified_finite(e: &Expr) -> bool {
    let Some(f) = HOOK.get() else {
        return false;
    };
    if ACTIVE.with(|a| a.replace(true)) {
        return false;
    }
    /// Clears the flag on every exit, unwinding included.
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE.with(|a| a.set(false));
        }
    }
    let _reset = Reset;
    let previous = crate::build::take_deferred_error();
    let finite = f(e);
    let _ = crate::build::take_deferred_error();
    if let Some(error) = previous {
        crate::build::defer_error(error);
    }
    finite
}
