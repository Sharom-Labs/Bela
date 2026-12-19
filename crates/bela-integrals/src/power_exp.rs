//! bela extension (not in SymPy 1.14): integrate `b**f(x)` as
//! `exp(f(x)*log(b))` when every method fails on the power itself.
//!
//! For `b != 0` free of `x`, `b**w = exp(w*log(b))` is the definition of the
//! principal power for every complex `w`, so the rewrite is exact and any
//! antiderivative of the rewritten integrand is one of the original.
//! SymPy's methods recognise `exp(-x**2*log(2))` (an `erf`) but not
//! `2**(-x**2)`, which stays unevaluated. The rewrite runs only after every
//! method has failed, so an integral bela answered before keeps its
//! answer, and its result must differentiate back to the integrand at every
//! probe point (the standard of the Meijer-G repairs).
use super::has;
use super::integral::EvalKw;
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Expr, Node, Special};
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PowerExpContextInternal {
    /// `f` with each `b**e` (`b` nonzero and finite, free of `x`, not `E`;
    /// `e` depending on `x`) written as `exp(e*log(b))`, or None when there
    /// is no such power.
    fn powers_as_exp(&self, f: &Expr, x: &Expr, bases: &mut Vec<Expr>) -> Result<Option<Expr>>;
    /// The antiderivative of `f` found through `powers_as_exp`, checked at
    /// every probe point, or None.
    fn integrate_powers_as_exp(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>>;
}

impl PowerExpContextInternal for crate::Context {
    fn powers_as_exp(&self, f: &Expr, x: &Expr, bases: &mut Vec<Expr>) -> Result<Option<Expr>> {
        let mut changed = false;
        let g = self.replace_bottom_up(f, &mut |e| {
            let Node::Pow([b, w]) = e.node() else {
                return Ok(None);
            };
            if has(b, x)
                || !has(w, x)
                || matches!(b.node(), Node::Special(Special::E))
                || facts(b).zero() != Some(false)
                || facts(b).finite() != Some(true)
            {
                return Ok(None);
            }
            changed = true;
            if !bases.contains(b) {
                bases.push(b.clone());
            }
            Ok(Some(self.exp1(&self.mul_(vec![w.clone(), self.log1(b)]))))
        })?;
        Ok(changed.then_some(g))
    }
    fn integrate_powers_as_exp(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>> {
        let mut bases = vec![];
        let Some(g) = self.powers_as_exp(f, x, &mut bases)? else {
            return Ok(None);
        };
        let r = match self.eval_integral(&g, x, kw) {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(None),
            Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
            Err(_) => return Ok(None),
        };
        if super::has_integral(&r)
            || !super::meijer::antiderivative_valid_everywhere(self, f, x, &r)
        {
            return Ok(None);
        }
        // `exp(w*log(b))` back as `b**w` in the result, when that is
        // still right at every probe.
        let logs: Vec<Expr> = bases.iter().map(|b| self.log1(b)).collect();
        let back = self.replace_bottom_up(&r, &mut |e| {
            let Node::Func(crate::expr::Func::Exp, args) = e.node() else {
                return Ok(None);
            };
            let factors = self.make_mul_args(&args[0]);
            for (b, l) in bases.iter().zip(&logs) {
                if let Some(i) = factors.iter().position(|t| t == l) {
                    let mut w = factors.clone();
                    w.remove(i);
                    return Ok(Some(self.pow_(b, &self.mul_(w))));
                }
            }
            Ok(None)
        })?;
        if back != r && super::meijer::antiderivative_valid_everywhere(self, f, x, &back) {
            return Ok(Some(back));
        }
        Ok(Some(r))
    }
}
