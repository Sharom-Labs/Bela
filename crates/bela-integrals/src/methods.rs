//! The integration methods `Integral._eval_integral` dispatches to, as
//! hooks with SymPy's signatures.
//!
//! Each hook answers [`Attempt`]: `Done` with SymPy's answer, `Failed`
//! where SymPy's method gives up (returns None or raises
//! `NotImplementedError`) so the dispatch moves on to the next method, or
//! `Unported` where the method might succeed in SymPy. On `Unported` the
//! dispatch stops and the integral stays unevaluated, so bela never
//! answers differently from SymPy, only less often. A later port replaces
//! the hook's body; the dispatch doesn't change.
//!
//! - `risch_integrate` (`sympy/integrals/risch.py`): ported, in
//!   [`super::risch`];
//! - `heurisch` and `heurisch_wrapper` (`heurisch.py`): ported, in
//!   [`super::heurisch`];
//! - `meijerint_indefinite` and `meijerint_definite` (`meijerint.py`):
//!   native in [`super::meijer`];
//! - `manualintegrate` (`manualintegrate.py`): ported, in [`super::manual`].
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::Expr;

use super::Conds;
use super::risch::RischError;
use super::risch::integrate::{RischOptions, risch_integrate_separate};
use bela_polytools::poly::is_polynomial_error;

/// The outcome of an integration method.
#[derive(Clone, Debug)]
pub(crate) enum Attempt<T = Expr> {
    Done(T),
    Failed,
    Unported,
}

#[cfg(test)]
#[path = "methods/tests.rs"]
mod tests;

#[cfg(test)]
#[test]
fn nonfinite_exponential_tower_declines_before_field_arithmetic() {
    use crate::expr::{Context, Func};
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let order = c.pow_(&c.float(-0.0), &x);
    for arg in [
        c.zero(),
        c.func_(Func::Sin, vec![c.func_(Func::Cos, vec![y])]),
    ] {
        let f = c.func_(Func::Bessely, vec![order.clone(), arg]);
        assert!(matches!(
            c.risch_integrate_hook(&f, &x, Conds::Piecewise).unwrap(),
            Attempt::Failed
        ));
        assert_eq!(
            c.integrate_kw(
                &f,
                &x,
                &super::integral::EvalKw::default_kw(Conds::Piecewise)
            )
            .unwrap(),
            c.integral_indef(&f, &x).unwrap()
        );
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MethodsContextInternal {
    /// `risch_integrate(f, x, separate_integral=True, conds=conds)`:
    /// `(result, NonElementaryIntegral or 0)`.
    ///
    /// SymPy's `NotImplementedError` is `Failed`. Anything bela can't do
    /// yet (a `RootSum` that doesn't evaluate, ...) is `Unported`.
    /// Attribute errors from the source algorithm (such as a NaN remainder
    /// lacking `.function`) propagate instead of silently losing the error.
    fn risch_integrate_hook(
        &self,
        f: &Expr,
        x: &Expr,
        conds: Conds,
    ) -> Result<Attempt<(Expr, Expr)>>;
    /// `heurisch_wrapper(f, x, hints=[])` (`conds='piecewise'`) or
    /// `heurisch(f, x, hints=[])`.
    ///
    /// SymPy catches `PolynomialError` there (`Failed`, as is `None`).
    fn heurisch_hook(&self, f: &Expr, x: &Expr, conds: Conds) -> Result<Attempt>;
    /// `meijerint_indefinite(f, x)`, and a fallback to use only when no
    /// later method succeeds: SymPy's result where bela knows it is wrong
    /// but keeps it (meijer/branch_check.rs), or its polar-parameter repair
    /// (meijer/repair.rs), so that a later method's answer is unchanged.
    fn meijerint_indefinite_hook(&self, f: &Expr, x: &Expr) -> Result<(Attempt, Option<Expr>)>;
    fn meijerint_indefinite_attempt(&self, f: &Expr, x: &Expr) -> Result<Attempt>;
    /// `meijerint_definite(f, x, a, b)`: `(result, condition)`.
    fn meijerint_definite_hook(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Attempt<(Expr, Expr)>>;
    /// `manualintegrate(f, x)`.
    ///
    /// SymPy catches `ValueError` and `PolynomialError` there (`Failed`);
    /// what bela can't do yet is `Unported`.
    fn manualintegrate_hook(&self, f: &Expr, x: &Expr) -> Result<Attempt>;
}

/// The work `heurisch` may take: its linear systems can be too large to hold.
const HEURISCH_WORK: u64 = 50_000_000;

/// Whether `e` reports that a step inside a method cannot handle an
/// expression the method itself built: it is no polynomial, isn't in the
/// field, has no such coefficient, or has no parts of the kind the next step
/// reads (`TypeError`, `AttributeError`, and `IndexError` in SymPy, whose
/// conversions return `None`), or a number in it is too large to evaluate
/// (`exp(exp(exp(5)))`). Host errors, the recursion limit, and failed
/// assertions are none of these.
fn is_step_failure(e: &Error) -> bool {
    matches!(
        e,
        Error::InvalidArgument(_)
            | Error::Polynomial(_)
            | Error::Unpack { .. }
            | Error::Type(_)
            | Error::Attribute(_)
            | Error::Index(_)
            | Error::Overflow(_)
            | Error::ShiftOverflow
            | Error::Memory
    ) || matches!(e, Error::NotImplemented(m)
        if m.ends_with("is too large for bela's polynomials")
            || m.ends_with("is too large for a dense polynomial"))
}

/// Whether the method that returned `e` for the integrand `f` has just failed,
/// so that the next one runs. An error about an integrand that isn't finite
/// itself is the caller's.
pub(crate) fn has_given_up(e: &Error, f: &Expr) -> bool {
    is_step_failure(e) && !is_nonfinite(f)
}

/// Whether an infinity or `nan` occurs in `f`.
fn is_nonfinite(f: &Expr) -> bool {
    use crate::expr::{Node, Special};
    crate::traverse::post_order(std::slice::from_ref(f))
        .iter()
        .any(|e| {
            matches!(
                e.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            )
        })
}

impl MethodsContextInternal for crate::Context {
    fn risch_integrate_hook(
        &self,
        f: &Expr,
        x: &Expr,
        conds: Conds,
    ) -> Result<Attempt<(Expr, Expr)>> {
        let opts = RischOptions {
            conds,
            ..Default::default()
        };
        Ok(match risch_integrate_separate(self, f, x, None, &opts) {
            Ok((r, i)) if !super::risch::check::is_wrong(self, f, x, &r, &i) => {
                Attempt::Done((r, i))
            }
            Ok(_) | Err(RischError::Err(Error::NotImplemented(_))) => Attempt::Failed,
            Err(RischError::Err(e)) if crate::recursion::is_recursion_error(&e) => return Err(e),
            // Unsupported marks an unported native step. Actual exceptions
            // from the ported algorithm escape from here, as with `risch=True`;
            // `risch_or_failed` decides on them where other methods follow.
            Err(RischError::Err(Error::Unsupported(_))) | Err(RischError::NonElementary) => {
                Attempt::Unported
            }
            Err(RischError::Err(error)) => return Err(error),
        })
    }
    fn heurisch_hook(&self, f: &Expr, x: &Expr, conds: Conds) -> Result<Attempt> {
        let opts = super::heurisch::HeurischOpts {
            hints: Some(vec![]),
            ..Default::default()
        };
        let r = crate::rule_based::within(HEURISCH_WORK, || {
            if conds == Conds::Piecewise {
                self.heurisch_wrapper(f, x, &opts)
            } else {
                self.heurisch(f, x, &opts)
            }
        });
        let Some(r) = r else {
            return Ok(Attempt::Failed);
        };
        match r {
            Ok(Some(r)) => Ok(Attempt::Done(r)),
            Ok(None) => Ok(Attempt::Failed),
            // `except PolynomialError`: other `BasePolynomialError`s, such
            // as `PolynomialDivisionFailed`, propagate.
            Err(Error::Polynomial(m)) if is_polynomial_error(&m) => Ok(Attempt::Failed),
            Err(e) if crate::recursion::is_recursion_error(&e) => Err(e),
            Err(Error::Unsupported(_)) => Ok(Attempt::Unported),
            // bela: as in `meijerint_indefinite_attempt`.
            Err(e) if has_given_up(&e, f) => Ok(Attempt::Failed),
            Err(e) => Err(e),
        }
    }
    fn meijerint_indefinite_hook(&self, f: &Expr, x: &Expr) -> Result<(Attempt, Option<Expr>)> {
        let wrong_kept = super::meijer::wrong_kept_count();
        let attempt = self.meijerint_indefinite_attempt(f, x)?;
        Ok(match attempt {
            Attempt::Done(r) if super::meijer::wrong_kept_count() != wrong_kept => {
                (Attempt::Failed, Some(r))
            }
            a => (a, None),
        })
    }
    fn meijerint_indefinite_attempt(&self, f: &Expr, x: &Expr) -> Result<Attempt> {
        // bela: the Meijer-G rewrite factors a power of a product as
        // `(x*A)**n -> x**n*A**n`, which for a noncommutative `A` (and a
        // complex `x`) is not an identity, and the branch check cannot probe
        // noncommutative symbols. SymPy 1.14 never reached this with
        // `(x*A)**n` (heurisch differentiated the power); under the adopted
        // #28893 derivative policy it would. Let the next method run.
        if !crate::assume::commutes(f) {
            return Ok(Attempt::Failed);
        }
        let declined = super::meijer::declined_count();
        let conditional = super::meijer::conditional_count();
        Ok(match self.meijerint_indefinite(f, x) {
            // bela: right only for positive parameters (meijer/
            // branch_check.rs); integrate does not answer with that
            // condition but runs SymPy's next method.
            Ok(Some(_)) if super::meijer::conditional_count() != conditional => Attempt::Failed,
            Ok(Some(r)) => Attempt::Done(r),
            // bela: every candidate was demonstrably wrong and declined
            // (meijer/branch_check.rs); SymPy's next method runs.
            Ok(None) if super::meijer::declined_count() != declined => Attempt::Failed,
            // The native rewrite covers only part of SymPy's table and its
            // recursive Mellin method: a `None` is SymPy's failure only
            // where SymPy's method provably fails too.
            Ok(None) => match self.meijerint_indefinite_fails(f, x) {
                Ok(false) => Attempt::Unported,
                Ok(true) => Attempt::Failed,
                Err(e) if has_given_up(&e, f) => Attempt::Failed,
                Err(e) => return Err(e),
            },
            Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
            // `except NotImplementedError: _debug(...)`; h stays None.
            Err(Error::NotImplemented(_)) => Attempt::Failed,
            // bela: an argument that a step inside the method rejects is the
            // method's failure, not the caller's, and the next method runs,
            // unless the integrand itself is not finite.
            Err(e) if has_given_up(&e, f) => Attempt::Failed,
            Err(Error::Unsupported(_)) => Attempt::Unported,
            Err(e) => return Err(e),
        })
    }
    fn meijerint_definite_hook(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Attempt<(Expr, Expr)>> {
        use super::meijer::DefiniteOutcome;
        Ok(match self.meijer_definite_outcome(f, x, a, b) {
            Ok(DefiniteOutcome::Value(r, q)) => Attempt::Done((r, q)),
            Ok(DefiniteOutcome::Divergent | DefiniteOutcome::Failed) => Attempt::Failed,
            Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
            // `try_meijerg`: `except NotImplementedError: res = None`.
            Err(Error::NotImplemented(_)) => Attempt::Failed,
            // As in `meijerint_indefinite_attempt`.
            Err(e) if has_given_up(&e, f) => Attempt::Failed,
            Ok(DefiniteOutcome::Unported) | Err(Error::Unsupported(_)) => Attempt::Unported,
            Err(e) => return Err(e),
        })
    }
    fn manualintegrate_hook(&self, f: &Expr, x: &Expr) -> Result<Attempt> {
        match self.manualintegrate(f, x) {
            Ok(r) => Ok(Attempt::Done(r)),
            Err(Error::InvalidArgument(_)) => Ok(Attempt::Failed),
            Err(Error::Polynomial(m)) if is_polynomial_error(&m) => Ok(Attempt::Failed),
            Err(e) if crate::recursion::is_recursion_error(&e) => Err(e),
            Err(Error::Unsupported(_)) => Ok(Attempt::Unported),
            // bela: as in `meijerint_indefinite_attempt`.
            Err(Error::NotImplemented(_)) => Ok(Attempt::Failed),
            Err(e) if has_given_up(&e, f) => Ok(Attempt::Failed),
            Err(e) => Err(e),
        }
    }
}
