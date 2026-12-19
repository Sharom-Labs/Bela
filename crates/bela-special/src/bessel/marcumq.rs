//! The generalized Marcum Q-function `marcumq(m, a, b)`: `eval`, `fdiff`,
//! `is_zero` and its rewrites as an `Integral`, a `Sum` and finite sums of
//! `besseli`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::util::*;
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Special};

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BesselMarcumqContext {
    /// `marcumq(m, a, b).rewrite(Integral, x=x)` (`Sum` with `k=k` when
    /// `sum`), with a new `Dummy` for a missing variable.
    fn marcumq_rewrite_as(
        &self,
        m: &Expr,
        a: &Expr,
        b: &Expr,
        sum: bool,
        var: Option<&Expr>,
    ) -> Result<Expr>;
}

impl BesselMarcumqContext for crate::Context {
    fn marcumq_rewrite_as(
        &self,
        m: &Expr,
        a: &Expr,
        b: &Expr,
        sum: bool,
        var: Option<&Expr>,
    ) -> Result<Expr> {
        self.check_all([m, a, b])?;
        let v = match var {
            Some(v) => v.clone(),
            None => self.new_dummy(Some(if sum { "k" } else { "x" }), &[]),
        };
        let oo = self.special(Special::Infinity);
        let two = self.int(2);
        if sum {
            // exp(-(a**2 + b**2)/2)*Sum((a/b)**k*besseli(k, a*b), [k, 1 - m, oo])
            let ex = self.exp1(&self.div_(&self.neg_(&self.a2(&self.sqr(a), &self.sqr(b))), &two));
            let f = self.m2(
                &self.pow_(&self.div_(a, b), &v),
                &self.sf2(Func::Besseli, &v, &self.m2(a, b)),
            );
            let lim = self.tup(vec![v, self.sub_(&self.one(), m), oo]);
            let s = self.limits_new_(Compound::Sum, &f, vec![lim], 1)?;
            return Ok(self.m2(&ex, &s));
        }
        // a**(1 - m)*Integral(x**m*exp(-(x**2 + a**2)/2)*besseli(m - 1, a*x), [x, b, oo])
        let ex = self.exp1(&self.div_(&self.neg_(&self.a2(&self.sqr(&v), &self.sqr(a))), &two));
        let bi = self.sf2(Func::Besseli, &self.sub_(m, &self.one()), &self.m2(a, &v));
        let f = self.m2(&self.m2(&self.pow_(&v, m), &ex), &bi);
        let lim = self.tup(vec![v, b.clone(), oo]);
        let i = self.limits_new_(Compound::Integral, &f, vec![lim], 1)?;
        Ok(self.m2(&self.pow_(a, &self.sub_(&self.one(), m)), &i))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BesselMarcumqContextInternal {
    /// `uppergamma(m, b**2/2)/gamma(m)`.
    fn mq_a_zero(&self, m: &Expr, b: &Expr) -> Expr;
    /// `1 - 1/exp(a**2/2)`.
    fn mq_b_zero(&self, a: &Expr) -> Expr;
    /// `exp(-a**2)`.
    fn exp_neg_sq(&self, a: &Expr) -> Expr;
    /// `marcumq.eval(m, a, b)`.
    fn eval_marcumq(&self, m: &Expr, a: &Expr, b: &Expr) -> Option<Expr>;
    /// `marcumq.fdiff(i + 1)`.
    fn marcumq_fdiff(&self, args: &[Expr], i: usize) -> Option<Expr>;
    /// `marcumq._eval_is_zero`.
    fn marcumq_is_zero(&self, args: &[Expr]) -> Option<bool>;
    /// `marcumq._eval_rewrite_as_besseli`.
    fn marcumq_as_besseli(&self, m: &Expr, a: &Expr, b: &Expr) -> Option<Expr>;
}

impl BesselMarcumqContextInternal for crate::Context {
    fn mq_a_zero(&self, m: &Expr, b: &Expr) -> Expr {
        let u = self.sf2(Func::Uppergamma, m, &self.m2(&self.sqr(b), &self.half()));
        self.div_(&u, &self.sf1(Func::Gamma, m))
    }
    fn mq_b_zero(&self, a: &Expr) -> Expr {
        let e = self.exp1(&self.m2(&self.sqr(a), &self.half()));
        self.sub_(&self.one(), &self.div_(&self.one(), &e))
    }
    fn exp_neg_sq(&self, a: &Expr) -> Expr {
        self.exp1(&self.neg_(&self.sqr(a)))
    }
    fn eval_marcumq(&self, m: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
        let zero_lit = |e: &Expr| is_int_zero(e);
        if zero_lit(a) {
            if zero_lit(m) && zero_lit(b) {
                return Some(self.zero());
            }
            return Some(self.mq_a_zero(m, b));
        }
        if zero_lit(m) && zero_lit(b) {
            return Some(self.mq_b_zero(a));
        }
        if a == b {
            let a2 = self.sqr(a);
            let ea = self.exp_neg_sq(a);
            if is_int_one(m) {
                let s = self.a2(
                    &self.one(),
                    &self.m2(&ea, &self.sf2(Func::Besseli, &self.zero(), &a2)),
                );
                return Some(self.m2(&s, &self.half()));
            }
            if is_int(m, 2) {
                let i0 = self.m2(
                    &self.m2(&self.half(), &ea),
                    &self.sf2(Func::Besseli, &self.zero(), &a2),
                );
                let i1 = self.m2(&ea, &self.sf2(Func::Besseli, &self.one(), &a2));
                return Some(self.add_(vec![self.half(), i0, i1]));
            }
        }
        if t(a, Fact::Zero) {
            if t(m, Fact::Zero) && t(b, Fact::Zero) {
                return Some(self.zero());
            }
            return Some(self.mq_a_zero(m, b));
        }
        if t(m, Fact::Zero) && t(b, Fact::Zero) {
            return Some(self.mq_b_zero(a));
        }
        None
    }
    fn marcumq_fdiff(&self, args: &[Expr], i: usize) -> Option<Expr> {
        let (m, a, b) = (&args[0], &args[1], &args[2]);
        let one = self.one();
        match i {
            // a*(-marcumq(m, a, b) + marcumq(1 + m, a, b))
            1 => {
                let q = self.sfn(Func::Marcumq, args);
                let q1 = self.sfn(Func::Marcumq, &[self.a2(&one, m), a.clone(), b.clone()]);
                Some(self.m2(a, &self.a2(&self.neg_(&q), &q1)))
            }
            // (-b**m/a**(m - 1))*exp(-(a**2 + b**2)/2)*besseli(m - 1, a*b)
            2 => {
                let m1 = self.sub_(m, &one);
                let c = self.div_(&self.neg_(&self.pow_(b, m)), &self.pow_(a, &m1));
                let ex = self.exp1(&self.div_(
                    &self.neg_(&self.a2(&self.sqr(a), &self.sqr(b))),
                    &self.int(2),
                ));
                let bi = self.sf2(Func::Besseli, &m1, &self.m2(a, b));
                Some(self.m2(&self.m2(&c, &ex), &bi))
            }
            _ => None,
        }
    }
    fn marcumq_is_zero(&self, args: &[Expr]) -> Option<bool> {
        args.iter().all(|a| t(a, Fact::Zero)).then_some(true)
    }
    fn marcumq_as_besseli(&self, m: &Expr, a: &Expr, b: &Expr) -> Option<Expr> {
        if a != b {
            return None;
        }
        let a2 = self.sqr(a);
        let ea = self.exp_neg_sq(a);
        let i0 = self.sf2(Func::Besseli, &self.zero(), &a2);
        if is_int_one(m) {
            let s = self.a2(&self.one(), &self.m2(&ea, &i0));
            return Some(self.div_(&s, &self.int(2)));
        }
        let k = as_int(m).filter(|&k| k >= 2)?;
        let mut s = self.zero();
        for i in 1..k {
            s = self.a2(&s, &self.sf2(Func::Besseli, &self.int(i), &a2));
        }
        let half_i0 = self.div_(&self.m2(&ea, &i0), &self.int(2));
        Some(self.add_(vec![self.a2(&self.half(), &half_i0), self.m2(&ea, &s)]))
    }
}
