//! `Integral._eval_derivative`: the Leibniz rule.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.

use crate::error::Result;
use crate::expr::{Context, Expr};

use super::is_integral;

impl Context {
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
