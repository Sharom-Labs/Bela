//! `Integral.as_sum(n, method, evaluate)`: the Riemann sums and the
//! trapezoid rule.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntegralAsSumContext {
    /// `Integral.as_sum(n, method, evaluate)`; `n = None` is a positive
    /// integer Dummy `n`.
    fn integral_as_sum(
        &self,
        e: &Expr,
        n: Option<&Expr>,
        method: &str,
        evaluate: bool,
    ) -> Result<Expr>;
}

impl IntegralAsSumContext for crate::Context {
    fn integral_as_sum(
        &self,
        e: &Expr,
        n: Option<&Expr>,
        method: &str,
        evaluate: bool,
    ) -> Result<Expr> {
        self.check(e)?;
        let limits = &e.args()[1..];
        if limits.len() > 1 {
            return Err(Error::NotImplemented(
                "Multidimensional midpoint rule not implemented yet".into(),
            ));
        }
        let l = limits[0].args();
        if l.len() != 3
            || facts(&l[1]).finite() == Some(false)
            || facts(&l[2]).finite() == Some(false)
        {
            return Err(Error::InvalidArgument(
                "Expecting a definite integral over a finite interval.".into(),
            ));
        }
        let pos_int = [(Fact::Integer, true), (Fact::Positive, true)];
        let n = match n {
            Some(n) => n.clone(),
            None => self.dummy(Some("n"), &pos_int, None)?,
        };
        let f = facts(&n);
        if f.positive() == Some(false) || f.integer() == Some(false) || f.finite() == Some(false) {
            return Err(Error::InvalidArgument(format!(
                "n must be a positive integer, got {}",
                crate::display::to_str(&n)
            )));
        }
        let (x, a, b) = (&l[0], &l[1], &l[2]);
        let dx = self.div_(&self.sub_(b, a), &n);
        let k = self.dummy(Some("k"), &pos_int, None)?;
        let func = &e.args()[0];
        let one = self.one();
        let at = |p: &Expr| self.subs_(func, x, p);
        let kdx = self.mul_(vec![k.clone(), dx.clone()]);
        let sum = |p: &Expr, hi: &Expr| -> Result<Expr> { self.sum1(&at(p)?, &k, &one, hi) };
        let result = match method {
            "left" => {
                let km1 = self.sub_(&k, &one);
                let p = self.add_(vec![a.clone(), self.mul_(vec![km1, dx.clone()])]);
                self.mul_(vec![dx.clone(), sum(&p, &n)?])
            }
            "right" => {
                let p = self.add_(vec![a.clone(), kdx.clone()]);
                self.mul_(vec![dx.clone(), sum(&p, &n)?])
            }
            "midpoint" => {
                let half = self.div_(&dx, &self.int(2));
                let p = self.sub_(&self.add_(vec![a.clone(), kdx.clone()]), &half);
                self.mul_(vec![dx.clone(), sum(&p, &n)?])
            }
            "trapezoid" => {
                let ends = self.div_(&self.add_(vec![at(a)?, at(b)?]), &self.int(2));
                let p = self.add_(vec![a.clone(), kdx.clone()]);
                let s = sum(&p, &self.sub_(&n, &one))?;
                self.mul_(vec![dx.clone(), self.add_(vec![ends, s])])
            }
            _ => {
                return Err(Error::InvalidArgument(format!("Unknown method {method}")));
            }
        };
        if evaluate {
            self.doit(&result)
        } else {
            Ok(result)
        }
    }
}
