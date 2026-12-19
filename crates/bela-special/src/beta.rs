//! The incomplete beta functions `betainc` and `betainc_regularized`, and
//! `beta.doit` (`sympy/functions/special/beta_functions.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::assume::facts;
use crate::expr::{Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BetaContext {
    /// `beta(*args).doit()` of `e`, with `x` and `y` its arguments (after
    /// their own `doit` when deep; `y` is `x` for a one-argument `beta`).
    fn beta_doit(&self, e: &Expr, x: &Expr, y: &Expr) -> crate::Result<Expr>;
}

impl BetaContext for crate::Context {
    fn beta_doit(&self, e: &Expr, x: &Expr, y: &Expr) -> crate::Result<Expr> {
        self.check_all([e, x, y])?;
        let a = crate::order::sympy_args(e);
        let single = a.len() == 1;
        let (xold, yold) = (&a[0], if single { &a[0] } else { &a[1] });
        if facts(y).zero() == Some(true) || facts(x).zero() == Some(true) {
            return Ok(self.zoo());
        }
        if is_int_one(y) {
            return Ok(self.div_(&self.one(), x));
        }
        if is_int_one(x) {
            return Ok(self.div_(&self.one(), y));
        }
        if *y == self.a2(x, &self.one()) {
            // 1/(x*y*catalan(x))
            let d = self.mul_(vec![x.clone(), y.clone(), self.sf1(Func::Catalan, x)]);
            return Ok(self.div_(&self.one(), &d));
        }
        let sum = self.a2(x, y);
        let s = facts(&sum);
        if s.integer() == Some(true)
            && s.negative() == Some(true)
            && facts(x).integer() == Some(false)
            && facts(y).integer() == Some(false)
        {
            return Ok(self.zero());
        }
        if x == xold && y == yold && !single {
            return Ok(e.clone());
        }
        Ok(self.sf2(Func::Beta, x, y))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BetaContextInternal {
    /// `fdiff` of `betainc` and `betainc_regularized`: only with respect
    /// to the limits `x1` and `x2`.
    fn betainc_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Option<Expr>;
    /// `_eval_conjugate` of `betainc` and `betainc_regularized`.
    fn betainc_conjugate(&self, f: Func, a: &[Expr]) -> Expr;
}

impl BetaContextInternal for crate::Context {
    fn betainc_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Option<Expr> {
        let (a, b, x1, x2) = (&args[0], &args[1], &args[2], &args[3]);
        let one = self.one();
        // (1 - x)**(b - 1)*x**(a - 1)
        let kernel = |x: &Expr| {
            self.m2(
                &self.pow_(&self.sub_(&one, x), &self.sub_(b, &one)),
                &self.pow_(x, &self.sub_(a, &one)),
            )
        };
        let v = match i {
            2 => self.neg_(&kernel(x1)),
            3 => kernel(x2),
            _ => return None,
        };
        Some(if f == Func::BetaincRegularized {
            self.div_(&v, &self.sf2(Func::Beta, a, b))
        } else {
            v
        })
    }
    fn betainc_conjugate(&self, f: Func, a: &[Expr]) -> Expr {
        self.func_(f, a.iter().map(|x| self.conjugate_(x)).collect())
    }
}
