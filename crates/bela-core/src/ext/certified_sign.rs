//! The certified sign of a number, from the ball evaluator
//! (`bela-ball-eval`, registered by the subsystems at install time).
//!
//! Decisions that would otherwise trust a rounded `evalf` (an exact zero or
//! an infinity from an argument rounded onto a branch point, as in
//! `acosh(1 + 10**-30)`) ask here instead, and stay undecided when the
//! interval does not exclude zero.

use std::cell::Cell;
use std::sync::OnceLock;

use crate::expr::{Expr, Node, Special};
use crate::number::Number;

/// What the ball evaluator proved about a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertifiedSign {
    /// Real and strictly positive.
    Positive,
    /// Real and strictly negative.
    Negative,
    /// Not proved: unsupported, nonreal, or the enclosure contains zero.
    Unknown,
}

/// The ball evaluator's sign test for a number (no free symbols).
pub type CertifiedSignFn = fn(&Expr) -> CertifiedSign;

static HOOK: OnceLock<CertifiedSignFn> = OnceLock::new();
type CompareFn = fn(&Expr, &Expr) -> Option<std::cmp::Ordering>;
static COMPARE: OnceLock<CompareFn> = OnceLock::new();
type ZeroFn = fn(&Expr) -> Result<Option<bool>, ()>;
static ZERO: OnceLock<ZeroFn> = OnceLock::new();

thread_local! {
    /// The evaluator may consult the assumptions, which may come back here.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    /// Whether a fact about an expression is being deduced.
    static FACT: Cell<bool> = const { Cell::new(false) };
    /// Whether a number is zero, by whether a fact was asked for: `evalf` asks
    /// at each of its precisions. Emptied by `clear_cache`.
    static ZEROS: crate::build::memo::Memo<bool, Result<Option<bool>, ()>> = Default::default();
}

pub(crate) fn clear_memo() {
    crate::build::memo::clear(&ZEROS);
}

/// Run `f`, which deduces a fact. Constructors ask for facts, so that every
/// proof must be cheap, and may be given up.
pub(crate) fn for_a_fact<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            FACT.set(self.0);
        }
    }
    let _restore = Restore(FACT.replace(true));
    f()
}

/// Whether [`for_a_fact`] runs.
pub fn asked_for_a_fact() -> bool {
    FACT.get()
}

/// Register the certified sign test (the first registration wins).
pub fn register(f: CertifiedSignFn) {
    let _ = HOOK.set(f);
}

/// The certified sign of `e`, or `Unknown` when nothing is installed, the
/// evaluator cannot separate the value from zero, or this is a nested call.
/// Errors deferred by the evaluator are discarded; errors already pending
/// in the caller are kept.
pub fn certified_sign(e: &Expr) -> CertifiedSign {
    let Some(f) = HOOK.get() else {
        return CertifiedSign::Unknown;
    };
    with_certifier(|| f(e)).unwrap_or(CertifiedSign::Unknown)
}

fn with_certifier<T>(f: impl FnOnce() -> T) -> Option<T> {
    if ACTIVE.with(|a| a.replace(true)) {
        return None;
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
    let value = f();
    let _ = crate::build::take_deferred_error();
    if let Some(error) = previous {
        crate::build::defer_error(error);
    }
    Some(value)
}

/// Register a comparison that proves both operands real before ordering them.
pub fn register_compare(f: CompareFn) {
    let _ = COMPARE.set(f);
}

/// Register the zero test for algebraic numbers.
pub fn register_zero(f: ZeroFn) {
    let _ = ZERO.set(f);
}

/// Whether an algebraic number is zero: `None` when the proof would take too
/// long, and an error for another number.
#[allow(clippy::result_unit_err)]
pub fn algebraic_zero(e: &Expr) -> Result<Option<bool>, ()> {
    let f = ZERO.get().ok_or(())?;
    let c = e.context();
    let known = || crate::build::memo::memoized(&ZEROS, 1024, &c, e, asked_for_a_fact(), || f(e));
    with_certifier(known).ok_or(())?
}

/// Compare finite numeric operands by enclosures, if they separate.
pub fn compare(lhs: &Expr, rhs: &Expr) -> Option<std::cmp::Ordering> {
    let f = COMPARE.get()?;
    with_certifier(|| f(lhs, rhs)).flatten()
}

/// [`certified_sign`] as an ordering against zero.
pub fn certified_ordering(e: &Expr) -> Option<std::cmp::Ordering> {
    match certified_sign(e) {
        CertifiedSign::Positive => Some(std::cmp::Ordering::Greater),
        CertifiedSign::Negative => Some(std::cmp::Ordering::Less),
        CertifiedSign::Unknown => None,
    }
}

/// Whether `value`, a rounded evaluation of `e`, cannot decide a zero or
/// sign test: an exact Float zero or an infinity from an expression that
/// applies a function. evalf rounds function arguments, so a value close to
/// a branch point or singularity comes out exactly 0 or oo; arithmetic
/// alone evaluates with enough precision.
pub fn untrusted_evaluation(e: &Expr, value: &Expr) -> bool {
    let rounded = match value.node() {
        Node::Number(n) => matches!(n, Number::Float(_)) && n.is_zero(),
        Node::Special(s) => matches!(
            s,
            Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
        ),
        _ => false,
    };
    rounded && applies_function(e) && !literal_infinity_dominates(e)
}

/// Whether `e` is a sum with one literal infinity whose other terms
/// evaluate to finite numbers: `erfinv(1/2) - oo` is -oo, with no rounding
/// involved (a rounded 0 among the other terms is finite all the same).
fn literal_infinity_dominates(e: &Expr) -> bool {
    let Node::Add(terms) = e.node() else {
        return false;
    };
    let infinite = |x: &Expr| {
        matches!(
            x.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        )
    };
    if terms.iter().filter(|x| infinite(x)).count() != 1 {
        return false;
    }
    let c = e.context();
    terms.iter().filter(|x| !infinite(x)).all(|x| {
        x.as_number().is_some()
            || c.evalf(x, 2, &crate::EvalfOptions::default())
                .is_ok_and(|v| matches!(v.as_number(), Some(Number::Float(_))))
    })
}

/// Whether `e` applies a function anywhere.
pub fn applies_function(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(..) | Node::Apply(..)))
}
