//! `Integral._eval_derivative`: the Leibniz rule.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.

use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::traverse::post_order;

use super::is_integral;

impl Context {
    /// Whether the integrand of `e` jumps at a place that moves with `sym`, as
    /// `Piecewise((1, y**2 < x), (0, True))` does at `y = sqrt(x)`. The integral
    /// changes with it, and the derivative under the integral sign, 0, says
    /// nothing of that.
    pub(crate) fn has_moving_jump(&self, e: &Expr, sym: &Expr) -> Result<bool> {
        let args = e.args();
        let bound: Vec<Expr> = args[1..].iter().map(|l| l.args()[0].clone()).collect();
        // In the integrand it is the variable of integration then, no parameter.
        if bound.contains(sym) {
            return Ok(false);
        }
        for n in post_order(&args[..1]) {
            let Node::Func(Func::Piecewise, pairs) = n.node() else {
                continue;
            };
            // The next pieces repeat a bound: `x < y`, then `y <= x < 2*y`.
            let mut seen: Vec<Expr> = vec![];
            for (i, pair) in pairs.iter().enumerate() {
                let (value, condition) = (&pair.args()[0], &pair.args()[1]);
                let Some(next) = pairs.get(i + 1).map(|p| &p.args()[0]) else {
                    continue;
                };
                let step = self.sub_(value, next);
                for r in post_order(std::slice::from_ref(condition)) {
                    let Node::Compound(k, sides) = r.node() else {
                        continue;
                    };
                    let symbols = self.free_symbols(&r);
                    if !k.is_relational()
                        || !symbols.contains(sym)
                        || !bound.iter().any(|y| symbols.contains(y))
                    {
                        continue;
                    }
                    let place = self.sub_(&sides[0], &sides[1]);
                    if seen.contains(&place) || seen.contains(&self.neg_(&place)) {
                        continue;
                    }
                    if !self.vanishes_with(&step, &place, sym)? {
                        return Ok(true);
                    }
                    seen.push(place);
                }
            }
        }
        Ok(false)
    }

    /// Whether `step` is known to be 0 where `place` is.
    fn vanishes_with(&self, step: &Expr, place: &Expr, sym: &Expr) -> Result<bool> {
        if step.is_zero() {
            return Ok(true);
        }
        let symbols = self.free_symbols(place);
        for s in std::iter::once(sym).chain(symbols.iter()) {
            if let Some(line) = self.linear_coeffs(place, std::slice::from_ref(s))
                && !line[0].is_zero()
            {
                let at = self.neg_(&self.div_(&line[1], &line[0]));
                return Ok(self.vanishes(&self.subs_(step, s, &at)?)? == Some(true));
            }
        }
        let (_, denominator) = self.as_numer_denom(&self.cancel_(&self.div_(step, place))?);
        Ok(!self
            .free_symbols(&denominator)
            .iter()
            .any(|s| symbols.contains(s)))
    }

    /// `Integral._eval_derivative(sym)`: the derivative of the last
    /// integration through its limits, and of the integrand under it.
    pub(crate) fn integral_eval_derivative(&self, e: &Expr, sym: &Expr) -> Result<Expr> {
        let args = e.args();
        let mut limits = args[1..].to_vec();
        let limit = limits.pop().expect("an Integral has a limit");
        let l = limit.args();
        let x = l[0].clone();
        let (a, b) = match l.len() {
            3 => (Some(l[1].clone()), Some(l[2].clone())),
            2 => (None, Some(l[1].clone())),
            _ => (None, None),
        };
        let f = if limits.is_empty() {
            args[0].clone()
        } else {
            self.integral_(&args[0], limits)?
        };
        // The integrand at the limit `ab`, times its derivative.
        let at = |ab: &Expr| -> Result<Expr> {
            let dab = self.diff1(ab, sym)?;
            if !crate::truthy(&dab) {
                return Ok(self.zero());
            }
            let mut g = f.clone();
            if is_integral(&g) {
                let ga = g.args();
                let ls = ga[1..]
                    .iter()
                    .map(|l| {
                        if l.args().len() == 1 && l.args()[0] == x {
                            self.tuple_(vec![x.clone(), x.clone()])
                        } else {
                            l.clone()
                        }
                    })
                    .collect();
                g = self.integral_(&ga[0], ls)?;
            }
            Ok(self.mul_(vec![self.subs_(&g, &x, ab)?, dab]))
        };
        let mut rv = self.zero();
        if let Some(b) = &b {
            rv = self.add_(vec![rv, at(b)?]);
        }
        if let Some(a) = &a {
            rv = self.sub_(&rv, &at(a)?);
        }
        if l.len() == 1 && *sym == x {
            rv = self.add_(vec![rv, f]);
        } else {
            let u = self.dummy(Some("u"), &[], None)?;
            let arg = self.subs_(&self.diff1(&self.subs_(&f, &x, &u)?, sym)?, &u, &x)?;
            if crate::truthy(&arg) {
                let i = self.integral_opt(&arg, &x, a.as_ref(), b.as_ref())?;
                rv = self.add_(vec![rv, i]);
            }
        }
        Ok(rv)
    }
}
