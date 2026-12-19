//! Construction of the `Integral` node and `Integral._eval_is_zero`.
//! Construction is shared with `Sum` and `Product` (`Context::limits_new`).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr};

impl Context {
    /// `Integral(function, *limits)` from limit tuples.
    pub fn integral_(&self, function: &Expr, limits: Vec<Expr>) -> Result<Expr> {
        self.limits_new_(Compound::Integral, function, limits, 1)
    }

    /// `Integral(function, x)`.
    pub fn integral_indef(&self, function: &Expr, x: &Expr) -> Result<Expr> {
        self.integral_(function, vec![self.tuple_(vec![x.clone()])])
    }

    /// `Integral(function, (x, a, b))` where `a` or `b` may be `None`, as
    /// `_process_limits` takes them: `(x, None, b)` is `(x, b)`, and
    /// `(x, a, None)` is `(x, a)` with the integrand negated.
    pub fn integral_opt(
        &self,
        function: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        let (l, orientation) = match (a, b) {
            (_, Some(b)) => {
                let mut v = vec![x.clone()];
                v.extend(a.cloned());
                v.push(b.clone());
                (v, 1)
            }
            (Some(a), None) => (vec![x.clone(), a.clone()], -1),
            (None, None) => (vec![x.clone()], 1),
        };
        self.limits_new_(
            Compound::Integral,
            function,
            vec![self.tuple_(l)],
            orientation,
        )
    }

    /// `Integral._eval_is_zero`.
    pub(crate) fn integral_is_zero(&self, e: &Expr) -> Option<bool> {
        let a = e.args();
        let (function, limits) = (&a[0], &a[1..]);
        let fz = facts(function).zero();
        if fz == Some(true) {
            return Some(true);
        }
        let mut got_none = false;
        for l in limits {
            let l = l.args();
            if l.len() == 3 {
                let z = if l[1] == l[2] {
                    Some(true)
                } else {
                    facts(&self.sub_(&l[1], &l[2])).zero()
                };
                match z {
                    Some(true) => return Some(true),
                    None => got_none = true,
                    _ => {}
                }
            }
        }
        let mut free = self.free_symbols(function);
        for xab in limits {
            let xab = xab.args();
            if xab.len() == 1 {
                free.insert(xab[0].clone());
                continue;
            }
            if xab.len() == 2 && !free.contains(&xab[0]) {
                match facts(&xab[1]).zero() {
                    Some(true) => return Some(true),
                    None => got_none = true,
                    _ => {}
                }
            }
            free.remove(&xab[0]);
            for i in &xab[1..] {
                free.extend(self.free_symbols(i));
            }
        }
        if fz == Some(false) && !got_none {
            return Some(false);
        }
        None
    }
}
