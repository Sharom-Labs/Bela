//! Proved local branches of ordered scalar functions, not boundary sampling.
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::Cell;

thread_local! {
    static BINDER_DEPTH: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn bound_scope_active() -> bool {
    BINDER_DEPTH.get() != 0
}

/// Do not interchange a merely pointwise branch proof with a bound operation.
/// Numeric-only comparison differences are uniform in the other parameters.
pub(super) struct BinderScope(usize);
impl BinderScope {
    pub(super) fn enter(e: &Expr) -> Option<Self> {
        if !matches!(
            e.node(),
            Node::Compound(
                Compound::Integral
                    | Compound::NonElementaryIntegral
                    | Compound::Sum
                    | Compound::Product
                    | Compound::Lambda
                    | Compound::Subs
                    | Compound::Derivative,
                _
            )
        ) {
            return None;
        }
        Some(Self(BINDER_DEPTH.with(|depth| {
            let previous = depth.get();
            depth.set(previous + 1);
            previous
        })))
    }
}
impl Drop for BinderScope {
    fn drop(&mut self) {
        BINDER_DEPTH.with(|depth| depth.set(self.0));
    }
}

#[cfg(test)]
#[path = "local_minmax/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLocalMinmaxContextInternal {
    /// Replace a Min/Max only when one argument dominates throughout a
    /// one-sided punctured neighbourhood of zero. Never traverse binders:
    /// pointwise dominance in an integration parameter need not be uniform.
    fn localize_minmax(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr>;
    fn localize_minmax_uncached(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr)
    -> Result<Expr>;
    fn local_difference_positive(
        &self,
        difference: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<bool>>;
}

impl AsymptoticLocalMinmaxContextInternal for crate::Context {
    fn localize_minmax(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr> {
        if !self.has_free(e, x) {
            return Ok(e.clone());
        }
        // cache::memo isolates the uniform/binder proof context for this
        // selector and for the leading-term/Order caches it consults.
        let key = (
            20,
            vec![
                Some(e.clone()),
                Some(x.clone()),
                logx.cloned(),
                Some(cdir.clone()),
            ],
        );
        match cache::memo(key, || {
            Ok(cache::Val::Expr(bela_core::recursion::light(|| {
                self.localize_minmax_uncached(e, x, logx, cdir)
            })??))
        })? {
            cache::Val::Expr(value) => Ok(value),
            _ => unreachable!(),
        }
    }
    fn localize_minmax_uncached(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        // In particular, leave Integral, Sum, Product, Lambda and Subs alone.
        if !matches!(
            e.node(),
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) | Node::Apply(..)
        ) {
            return Ok(e.clone());
        }
        // Equality germs must be localized before a surrounding function's
        // Taylor code substitutes the centre (a removable point value is not
        // its punctured limit). Reuse the same proof as leading terms.
        if matches!(e.node(), Node::Func(Func::Piecewise, _))
            && !bound_scope_active()
            && let Some(branch) = self.piecewise_punctured_branch(e, x, cdir)
        {
            return self.localize_minmax(&branch, x, logx, cdir);
        }
        let args = sympy_args(e);
        let localized = args
            .iter()
            .map(|arg| self.localize_minmax(arg, x, logx, cdir))
            .collect::<Result<Vec<_>>>()?;
        let rebuilt = if localized != args {
            self.rebuild_r(e, localized)?
        } else {
            e.clone()
        };
        // Exposing a constant pole is not a finite Taylor expansion. Leave
        // it to the function's existing pole/domain rejection, rather than
        // silently turning (for example) zeta(Max(1,x)) into a zoo series.
        if rebuilt != *e && has_illegal(&rebuilt) && !has_illegal(e) {
            return Ok(e.clone());
        }
        let Node::Func(f @ (Func::Min | Func::Max), args) = rebuilt.node() else {
            return Ok(rebuilt);
        };
        let radius = self.new_dummy(
            Some("local_radius"),
            &[(crate::assume::Fact::Positive, true)],
        );
        let direction = if cdir.is_zero() {
            self.one()
        } else {
            cdir.clone()
        };
        let path = self.mul_r(vec![direction, radius])?;
        for argument in args.iter() {
            let on_path = self.subs1(argument, x, &path)?;
            if facts(&on_path).extended_real() != Some(true) {
                return Ok(rebuilt);
            }
        }
        for candidate in args.iter() {
            let mut dominates = true;
            for other in args.iter() {
                if candidate == other {
                    continue;
                }
                let difference = self.sub_r(candidate, other)?;
                if difference.is_zero() {
                    continue;
                }
                let Some(positive) = self.local_difference_positive(&difference, x, logx, cdir)?
                else {
                    dominates = false;
                    break;
                };
                if positive != (*f == Func::Max) {
                    dominates = false;
                    break;
                }
            }
            if dominates {
                return Ok(candidate.clone());
            }
        }
        Ok(rebuilt)
    }
    fn local_difference_positive(
        &self,
        difference: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<bool>> {
        if BINDER_DEPTH.get() != 0
            && self
                .free_symbols(difference)
                .iter()
                .any(|symbol| symbol != x)
        {
            return Ok(None);
        }
        // The general Piecewise leading-term routine can skip a condition
        // whose value at the centre is unknown and then use its default.
        // That compatibility result is not a dominance certificate. Admit
        // parameter-only conditions (their leading terms retain all branches)
        // or an independently proved one-sided branch, never an undecided
        // x-dependent condition or a mere value at its boundary.
        for node in post_order(std::slice::from_ref(difference)) {
            if let Node::Func(Func::Piecewise, pairs) = node.node()
                && pairs
                    .iter()
                    .any(|pair| self.has_free_expr(&pair.args()[1], x))
                && self
                    .piecewise_branch_for_dominance(&node, x, cdir)
                    .is_none()
            {
                return Ok(None);
            }
        }
        let (coefficient, exponent) =
            match evaluation_result(self.asymptotic_leadterm(difference, x, logx, cdir)) {
                Ok(pair) => pair,
                // An unsuccessful sign proof is not a rejection of an already
                // accepted formal expression. Resource/type failures still escape.
                Err(error) if matches!(exc(&error), Exc::NotImpl | Exc::Pole | Exc::Value) => {
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
        if self.has_free(&coefficient, x)
            || self.has_free(&exponent, x)
            || facts(&exponent).real() != Some(true)
        {
            return Ok(None);
        }
        let direction = if cdir.is_zero() {
            self.one()
        } else {
            cdir.clone()
        };
        let leading_sign = self.mul_r(vec![coefficient, self.pow_r(&direction, &exponent)?])?;
        if positive(&leading_sign) == Some(true) {
            Ok(Some(true))
        } else if negative(&leading_sign) == Some(true) {
            Ok(Some(false))
        } else {
            Ok(None)
        }
    }
}
