//! The elliptic integrals of `sympy/functions/special/elliptic_integrals.py`:
//! `elliptic_k(m)`, `elliptic_f(z, m)`, `elliptic_e(m)` and
//! `elliptic_e(z, m)`, `elliptic_pi(n, m)` and `elliptic_pi(n, z, m)`.
//! Their `eval`, `fdiff`, `conjugate`, `is_zero`, rewrites and series.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::assume::{Fact, ask};
use crate::build::asymptotic::Logx;
use crate::error::Result;
use crate::expr::{Expr, Func, Special};
use bela_core::rewrite::Target;

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EllipticContextInternal {
    /// Whether `-pi/2 < z < pi/2` is known. Outside this real interval,
    /// the tangent substitution can lose whole periods of the integral.
    fn in_principal_real_interval(&self, z: &Expr) -> bool;
    /// Whether `atanh(sqrt(n - 1)*tan(z))/sqrt(n - 1)` is the integral of
    /// `1/(1 - n*sin(t)**2)` from 0 to `z`: the path must meet no pole.
    fn meets_no_elliptic_pole(&self, n: &Expr, z: &Expr) -> bool;
    fn ell_k(&self, m: &Expr) -> Expr;
    fn ell_e1(&self, m: &Expr) -> Expr;
    fn ell_e2(&self, z: &Expr, m: &Expr) -> Expr;
    fn ell_f(&self, z: &Expr, m: &Expr) -> Expr;
    /// `sqrt(1 - m*sin(z)**2)`.
    fn ell_fm(&self, z: &Expr, m: &Expr) -> Expr;
    /// `m in (oo, -oo)`.
    fn is_real_inf_lit(&self, m: &Expr) -> bool;
    /// `cls.eval(*args)` of an elliptic integral.
    fn eval_elliptic(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    fn eval_elliptic_k(&self, m: &Expr) -> Option<Expr>;
    fn eval_elliptic_f(&self, z: &Expr, m: &Expr) -> Option<Expr>;
    fn eval_elliptic_e1(&self, m: &Expr) -> Option<Expr>;
    fn eval_elliptic_e2(&self, z: &Expr, m: &Expr) -> Option<Expr>;
    fn eval_elliptic_pi3(&self, n: &Expr, z: &Expr, m: &Expr) -> Option<Expr>;
    fn eval_elliptic_pi2(&self, n: &Expr, m: &Expr) -> Option<Expr>;
    /// `fdiff(i + 1)` of an elliptic integral; `None` for
    /// `ArgumentIndexError`.
    fn elliptic_fdiff(&self, f: Func, a: &[Expr], i: usize) -> Option<Expr>;
    fn elliptic_pi3_fdiff(&self, a: &[Expr], i: usize) -> Option<Expr>;
    /// `(x.is_real and (x - 1).is_positive) is False`.
    fn not_beyond_one(&self, x: &Expr) -> bool;
    /// `_eval_conjugate` of an elliptic integral.
    fn elliptic_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `_eval_is_zero` of `elliptic_k` and `elliptic_f`.
    fn elliptic_is_zero(&self, f: Func, a: &[Expr]) -> Option<bool>;
    /// The rules of the elliptic integrals for `hyper`, `meijerg` and
    /// `Integral`.
    fn elliptic_rewrite(&self, f: Func, a: &[Expr], tg: Target) -> Result<Option<Expr>>;
    /// `_eval_nseries` of `elliptic_k` and the one-argument `elliptic_e`:
    /// `hyperexpand(self.rewrite(hyper)._eval_nseries(x, n=n, logx=logx))`.
    fn elliptic_nseries(
        &self,
        f: Func,
        a: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>>;
}

impl EllipticContextInternal for crate::Context {
    fn in_principal_real_interval(&self, z: &Expr) -> bool {
        if !t(z, Fact::Real) {
            return false;
        }
        let half_pi = self.div_(&self.pi_(), &self.int(2));
        let below = |lhs: &Expr, rhs: &Expr| {
            self.relational(crate::expr::Compound::StrictLessThan, lhs, rhs)
                .is_ok_and(|r| r == self.boolean(true))
        };
        below(&self.neg_(&half_pi), z) && below(z, &half_pi)
    }
    fn meets_no_elliptic_pole(&self, n: &Expr, z: &Expr) -> bool {
        let below_one = t(&self.sub_(n, &self.one()), Fact::Negative);
        if self.in_principal_real_interval(z) {
            // The poles are at sin(t)**2 = 1/n, which no real t has for n < 1.
            return below_one || {
                let s = self.sf1(Func::Sin, z);
                let rest = self.sub_(&self.m2(n, &self.m2(&s, &s)), &self.one());
                t(n, Fact::Real) && t(&rest, Fact::Negative)
            };
        }
        // For 0 <= n < 1 every pole has an odd multiple of pi/2 as its real
        // part. For n < 0 there are poles on the imaginary axis.
        below_one
            && t(n, Fact::Nonnegative)
            && t(z, Fact::Finite)
            && self.in_principal_real_interval(&self.sf1(Func::Re, z))
    }
    fn ell_k(&self, m: &Expr) -> Expr {
        self.sf1(Func::EllipticK, m)
    }
    fn ell_e1(&self, m: &Expr) -> Expr {
        self.sf1(Func::EllipticE, m)
    }
    fn ell_e2(&self, z: &Expr, m: &Expr) -> Expr {
        self.sf2(Func::EllipticE, z, m)
    }
    fn ell_f(&self, z: &Expr, m: &Expr) -> Expr {
        self.sf2(Func::EllipticF, z, m)
    }
    fn ell_fm(&self, z: &Expr, m: &Expr) -> Expr {
        self.sqrt1(&self.sub_(&self.one(), &self.m2(m, &self.sqr(&self.sf1(Func::Sin, z)))))
    }
    fn is_real_inf_lit(&self, m: &Expr) -> bool {
        is_oo(m) || is_neg_oo(m)
    }
    fn eval_elliptic(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        match (f, a.len()) {
            (Func::EllipticK, _) => self.eval_elliptic_k(&a[0]),
            (Func::EllipticF, _) => self.eval_elliptic_f(&a[0], &a[1]),
            (Func::EllipticE, 1) => self.eval_elliptic_e1(&a[0]),
            (Func::EllipticE, _) => self.eval_elliptic_e2(&a[0], &a[1]),
            (Func::EllipticPi, 2) => self.eval_elliptic_pi2(&a[0], &a[1]),
            (Func::EllipticPi, _) => self.eval_elliptic_pi3(&a[0], &a[1], &a[2]),
            _ => None,
        }
    }
    fn eval_elliptic_k(&self, m: &Expr) -> Option<Expr> {
        let pi = self.pi_();
        if t(m, Fact::Zero) {
            return Some(self.m2(&pi, &self.half()));
        }
        if is_half(m) {
            // 8*pi**(3/2)/gamma(-1/4)**2
            let g = self.sqr(&self.sf1(Func::Gamma, &self.ratq(-1, 4)));
            return Some(self.div_(
                &self.m2(&self.int(8), &self.pow_(&pi, &self.ratq(3, 2))),
                &g,
            ));
        }
        if is_int_one(m) {
            return Some(self.zoo());
        }
        if is_int(m, -1) {
            // gamma(1/4)**2/(4*sqrt(2*pi))
            let g = self.sqr(&self.sf1(Func::Gamma, &self.ratq(1, 4)));
            let d = self.m2(&self.int(4), &self.sqrt1(&self.m2(&self.int(2), &pi)));
            return Some(self.div_(&g, &d));
        }
        let i = self.i_unit();
        let ioo = self.m2(&i, &self.special(Special::Infinity));
        let inoo = self.m2(&i, &self.special(Special::NegativeInfinity));
        if self.is_real_inf_lit(m) || *m == ioo || *m == inoo || is_sp(m, Special::ComplexInfinity)
        {
            return Some(self.zero());
        }
        None
    }
    fn eval_elliptic_f(&self, z: &Expr, m: &Expr) -> Option<Expr> {
        if t(z, Fact::Zero) {
            return Some(self.zero());
        }
        if t(m, Fact::Zero) {
            return Some(z.clone());
        }
        let k = self.div_(&self.m2(&self.int(2), z), &self.pi_());
        if t(&k, Fact::Integer) {
            return Some(self.m2(&k, &self.ell_k(m)));
        }
        if self.is_real_inf_lit(m) {
            return Some(self.zero());
        }
        if self.could_extract_minus_sign(z) {
            return Some(self.neg_(&self.ell_f(&self.neg_(z), m)));
        }
        None
    }
    fn eval_elliptic_e1(&self, m: &Expr) -> Option<Expr> {
        if t(m, Fact::Zero) {
            return Some(self.div_(&self.pi_(), &self.int(2)));
        }
        if is_int_one(m) {
            return Some(self.one());
        }
        if is_oo(m) {
            return Some(self.m2(&self.i_unit(), &self.special(Special::Infinity)));
        }
        if is_neg_oo(m) {
            return Some(self.special(Special::Infinity));
        }
        if is_sp(m, Special::ComplexInfinity) {
            return Some(self.zoo());
        }
        None
    }
    fn eval_elliptic_e2(&self, z: &Expr, m: &Expr) -> Option<Expr> {
        let k = self.div_(&self.m2(&self.int(2), z), &self.pi_());
        if t(m, Fact::Zero) {
            return Some(z.clone());
        }
        if t(z, Fact::Zero) {
            return Some(self.zero());
        }
        if t(&k, Fact::Integer) {
            return Some(self.m2(&k, &self.ell_e1(m)));
        }
        if self.is_real_inf_lit(m) {
            return Some(self.zoo());
        }
        if self.could_extract_minus_sign(z) {
            return Some(self.neg_(&self.ell_e2(&self.neg_(z), m)));
        }
        None
    }
    fn eval_elliptic_pi3(&self, n: &Expr, z: &Expr, m: &Expr) -> Option<Expr> {
        let one = self.one();
        if bela_core::build::memo::profile::is_native() && !n.is_zero() {
            // Don't introduce a hole at m=1 in the n=1 or n=m formula.
            if (n.is_one() || n == m) && (m.as_number().is_none() || m.is_one()) {
                return None;
            }
        }
        if t(n, Fact::Zero) {
            return Some(self.ell_f(z, m));
        }
        if t(m, Fact::Zero) && is_int_one(n) {
            // The integrand is sec(z)**2 here; tan is valid before the
            // first pole but cannot be continued as a definite real integral.
            if self.in_principal_real_interval(z) {
                return Some(self.sf1(Func::Tan, z));
            }
            // At a multiple of pi/2 the path ends at a pole or has passed one.
            let quarters = self.div_(&self.m2(&self.int(2), z), &self.pi_());
            return (t(&quarters, Fact::Integer) && t(&quarters, Fact::Nonzero))
                .then(|| self.zoo());
        }
        if is_int_one(n) {
            // elliptic_f(z, m) + (sqrt(1 - m*sin(z)**2)*tan(z) - elliptic_e(z, m))/(1 - m)
            let a = self.sub_(
                &self.m2(&self.ell_fm(z, m), &self.sf1(Func::Tan, z)),
                &self.ell_e2(z, m),
            );
            return Some(self.a2(&self.ell_f(z, m), &self.div_(&a, &self.sub_(&one, m))));
        }
        let k = self.div_(&self.m2(&self.int(2), z), &self.pi_());
        if t(&k, Fact::Integer) {
            return Some(self.m2(&k, &self.sf2(Func::EllipticPi, n, m)));
        }
        if t(m, Fact::Zero) && self.meets_no_elliptic_pole(n, z) {
            // atanh(sqrt(n - 1)*tan(z))/sqrt(n - 1)
            let s = self.sqrt1(&self.sub_(n, &one));
            let a = self.sf1(Func::Atanh, &self.m2(&s, &self.sf1(Func::Tan, z)));
            return Some(self.div_(&a, &s));
        }
        if n == m {
            // elliptic_f(z, n) - elliptic_pi(1, z, n) + tan(z)/sqrt(1 - n*sin(z)**2)
            let p = self.sfn(Func::EllipticPi, &[one.clone(), z.clone(), n.clone()]);
            let a = self.sub_(&self.ell_f(z, n), &p);
            return Some(self.a2(&a, &self.div_(&self.sf1(Func::Tan, z), &self.ell_fm(z, n))));
        }
        if self.is_real_inf_lit(n) || self.is_real_inf_lit(m) {
            return Some(self.zero());
        }
        if self.could_extract_minus_sign(z) {
            let p = self.sfn(Func::EllipticPi, &[n.clone(), self.neg_(z), m.clone()]);
            return Some(self.neg_(&p));
        }
        if self.is_real_infinite(m) || self.is_real_infinite(n) {
            return Some(self.zero());
        }
        None
    }
    fn eval_elliptic_pi2(&self, n: &Expr, m: &Expr) -> Option<Expr> {
        let one = self.one();
        if t(n, Fact::Zero) {
            return Some(self.ell_k(m));
        }
        if is_int_one(n) {
            return Some(self.zoo());
        }
        if t(m, Fact::Zero) {
            let d = self.m2(&self.int(2), &self.sqrt1(&self.sub_(&one, n)));
            return Some(self.div_(&self.pi_(), &d));
        }
        if m.is_one() {
            let s = self.sf1(Func::Sign, &self.sub_(n, &one));
            return Some(self.div_(&self.special(Special::NegativeInfinity), &s));
        }
        if n == m {
            return Some(self.div_(&self.ell_e1(n), &self.sub_(&one, n)));
        }
        if self.is_real_inf_lit(n) || self.is_real_inf_lit(m) {
            return Some(self.zero());
        }
        if self.is_real_infinite(m) || self.is_real_infinite(n) {
            return Some(self.zero());
        }
        None
    }
    fn elliptic_fdiff(&self, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        let one = self.one();
        let two = self.int(2);
        Some(match (f, a.len(), i) {
            // (elliptic_e(m) - (1 - m)*elliptic_k(m))/(2*m*(1 - m))
            (Func::EllipticK, _, _) => {
                let m = &a[0];
                let om = self.sub_(&one, m);
                let num = self.sub_(&self.ell_e1(m), &self.m2(&om, &self.ell_k(m)));
                self.div_(&num, &self.m2(&self.m2(&two, m), &om))
            }
            (Func::EllipticF, _, 0) => self.div_(&one, &self.ell_fm(&a[0], &a[1])),
            (Func::EllipticF, _, 1) => {
                let (z, m) = (&a[0], &a[1]);
                let om = self.sub_(&one, m);
                let t1 = self.div_(&self.ell_e2(z, m), &self.m2(&self.m2(&two, m), &om));
                let t2 = self.div_(&self.ell_f(z, m), &self.m2(&two, m));
                let t3 = self.div_(
                    &self.sf1(Func::Sin, &self.m2(&two, z)),
                    &self.m2(&self.m2(&self.int(4), &om), &self.ell_fm(z, m)),
                );
                self.sub_(&self.sub_(&t1, &t2), &t3)
            }
            (Func::EllipticE, 2, 0) => self.ell_fm(&a[0], &a[1]),
            (Func::EllipticE, 2, 1) => {
                let (z, m) = (&a[0], &a[1]);
                self.div_(
                    &self.sub_(&self.ell_e2(z, m), &self.ell_f(z, m)),
                    &self.m2(&two, m),
                )
            }
            (Func::EllipticE, 1, 0) => {
                let m = &a[0];
                self.div_(
                    &self.sub_(&self.ell_e1(m), &self.ell_k(m)),
                    &self.m2(&two, m),
                )
            }
            (Func::EllipticPi, 3, _) => return self.elliptic_pi3_fdiff(a, i),
            (Func::EllipticPi, 2, 0) => {
                let (n, m) = (&a[0], &a[1]);
                let p = self.sfn(Func::EllipticPi, a);
                let num = self.add_(vec![
                    self.ell_e1(m),
                    self.div_(&self.m2(&self.sub_(m, n), &self.ell_k(m)), n),
                    self.div_(&self.m2(&self.sub_(&self.sqr(n), m), &p), n),
                ]);
                let den = self.m2(&self.m2(&two, &self.sub_(m, n)), &self.sub_(n, &one));
                self.div_(&num, &den)
            }
            (Func::EllipticPi, 2, 1) => {
                let (n, m) = (&a[0], &a[1]);
                let p = self.sfn(Func::EllipticPi, a);
                let num = self.a2(&self.div_(&self.ell_e1(m), &self.sub_(m, &one)), &p);
                self.div_(&num, &self.m2(&two, &self.sub_(n, m)))
            }
            _ => return None,
        })
    }
    fn elliptic_pi3_fdiff(&self, a: &[Expr], i: usize) -> Option<Expr> {
        let (n, z, m) = (&a[0], &a[1], &a[2]);
        let one = self.one();
        let two = self.int(2);
        let fm = self.ell_fm(z, m);
        let fnn = self.sub_(&one, &self.m2(n, &self.sqr(&self.sf1(Func::Sin, z))));
        let p = self.sfn(Func::EllipticPi, a);
        let s2z = self.sf1(Func::Sin, &self.m2(&two, z));
        Some(match i {
            0 => {
                let num = self.sub_(
                    &self.add_(vec![
                        self.ell_e2(z, m),
                        self.div_(&self.m2(&self.sub_(m, n), &self.ell_f(z, m)), n),
                        self.div_(&self.m2(&self.sub_(&self.sqr(n), m), &p), n),
                    ]),
                    &self.div_(&self.m2(&self.m2(n, &fm), &s2z), &self.m2(&two, &fnn)),
                );
                let den = self.m2(&self.m2(&two, &self.sub_(m, n)), &self.sub_(n, &one));
                self.div_(&num, &den)
            }
            1 => self.div_(&one, &self.m2(&fm, &fnn)),
            2 => {
                let m1 = self.sub_(m, &one);
                let num = self.sub_(
                    &self.a2(&self.div_(&self.ell_e2(z, m), &m1), &p),
                    &self.div_(&self.m2(m, &s2z), &self.m2(&self.m2(&two, &m1), &fm)),
                );
                self.div_(&num, &self.m2(&two, &self.sub_(n, m)))
            }
            _ => return None,
        })
    }
    fn not_beyond_one(&self, x: &Expr) -> bool {
        match ask(x, Fact::Real) {
            Some(false) => true,
            Some(true) => ask(&self.sub_(x, &self.one()), Fact::Positive) == Some(false),
            None => false,
        }
    }
    fn elliptic_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        let c: Vec<Expr> = a.iter().map(|x| self.conjugate_(x)).collect();
        let ok = match (f, a.len()) {
            (Func::EllipticPi, 3) => self.not_beyond_one(&a[0]) && self.not_beyond_one(&a[2]),
            (Func::EllipticPi, _) => true,
            _ => self.not_beyond_one(a.last().expect("an argument")),
        };
        ok.then(|| self.sfn(f, &c))
    }
    fn elliptic_is_zero(&self, f: Func, a: &[Expr]) -> Option<bool> {
        match f {
            Func::EllipticK => t(&a[0], Fact::Infinite).then_some(true),
            Func::EllipticF => {
                (t(&a[0], Fact::Zero) || self.is_real_infinite(&a[1])).then_some(true)
            }
            _ => None,
        }
    }
    fn elliptic_rewrite(&self, f: Func, a: &[Expr], tg: Target) -> Result<Option<Expr>> {
        let half = self.half();
        let one = self.one();
        let zero = self.zero();
        let pi = self.pi_();
        let one_arg = a.len() == 1;
        Ok(Some(match (f, tg) {
            (Func::EllipticK, Target::Fn(Func::Hyper)) => self.m2(
                &self.m2(&pi, &half),
                &self.hyper_(vec![half.clone(), half.clone()], vec![one], &a[0]),
            ),
            (Func::EllipticK, Target::Fn(Func::Meijerg)) => {
                let g = self.meijerg_(
                    vec![half.clone(), half],
                    vec![],
                    vec![zero.clone()],
                    vec![zero],
                    &self.neg_(&a[0]),
                );
                self.div_(&g, &self.int(2))
            }
            (Func::EllipticE, Target::Fn(Func::Hyper)) if one_arg => self.m2(
                &self.div_(&pi, &self.int(2)),
                &self.hyper_(vec![self.ratq(-1, 2), half], vec![one], &a[0]),
            ),
            (Func::EllipticE, Target::Fn(Func::Meijerg)) if one_arg => {
                let g = self.meijerg_(
                    vec![half, self.ratq(3, 2)],
                    vec![],
                    vec![zero.clone()],
                    vec![zero],
                    &self.neg_(&a[0]),
                );
                self.div_(&self.neg_(&g), &self.int(4))
            }
            (_, Target::Integral) => {
                let s2 = |m: &Expr, t: &Expr| {
                    self.sub_(&one, &self.m2(m, &self.sqr(&self.sf1(Func::Sin, t))))
                };
                let pi2 = self.div_(&pi, &self.int(2));
                match (f, a.len()) {
                    (Func::EllipticK, _) => {
                        let m = a[0].clone();
                        self.integral_rw(
                            a,
                            |t| self.div_(&one, &self.sqrt1(&s2(&m, t))),
                            zero,
                            pi2,
                        )?
                    }
                    (Func::EllipticF, _) => {
                        let m = a[1].clone();
                        self.integral_rw(
                            a,
                            |t| self.div_(&one, &self.sqrt1(&s2(&m, t))),
                            zero,
                            a[0].clone(),
                        )?
                    }
                    (Func::EllipticE, n) => {
                        let (z, m) = if n == 1 {
                            (pi2, a[0].clone())
                        } else {
                            (a[0].clone(), a[1].clone())
                        };
                        self.integral_rw(a, |t| self.sqrt1(&s2(&m, t)), zero, z)?
                    }
                    (_, n) => {
                        let (nn, z, m) = if n == 2 {
                            (a[0].clone(), pi2, a[1].clone())
                        } else {
                            (a[0].clone(), a[1].clone(), a[2].clone())
                        };
                        self.integral_rw(
                            a,
                            |t| self.div_(&one, &self.m2(&s2(&nn, t), &self.sqrt1(&s2(&m, t)))),
                            zero,
                            z,
                        )?
                    }
                }
            }
            _ => return Ok(None),
        }))
    }
    fn elliptic_nseries(
        &self,
        f: Func,
        a: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>> {
        if a.len() == 2 && matches!(f, Func::EllipticF | Func::EllipticE) {
            return incomplete_nseries(self, f, a, x, n, logx);
        }
        if !(f == Func::EllipticK || (f == Func::EllipticE && a.len() == 1)) {
            return Ok(None);
        }
        let h = self
            .elliptic_rewrite(f, a, Target::Fn(Func::Hyper))?
            .expect("a hyper form");
        let s = self.eval_nseries(&h, x, n, logx, &self.zero())?;
        Ok(Some(self.hyperexpand_(&s)))
    }
}

/// `F(z, m)` and `E(z, m)` for a constant `z` as a series in `m`: at 0 the
/// binomial series of the integrand by terms, whose derivatives have a
/// removable singularity there. `None` for the general method.
fn incomplete_nseries(
    c: &crate::Context,
    f: Func,
    a: &[Expr],
    x: &Expr,
    n: &Expr,
    logx: Logx,
) -> Result<Option<Expr>> {
    let (z, m) = (&a[0], &a[1]);
    if c.free_symbols(z).contains(x) {
        return Ok(None);
    }
    let at = c.limit(m, x, &c.zero(), "+")?;
    if !at.is_zero() && !at.is_one() {
        return Ok(None);
    }
    let rest = c.order_x(&c.pow_(x, n), x)?;
    let count = c.to_int(n)?;
    if at.is_one() {
        // Its derivatives at 1 are not known in closed form here.
        let cut = c.sub_(&c.sqr(&c.sf1(Func::Sin, z)), &c.one());
        if count > 1 || ask(&cut, Fact::Zero) != Some(false) {
            return Err(crate::build::expr_series_support::pole(format!(
                "Cannot expand {} around 0",
                c.sf2(f, z, m)
            )));
        }
        return Ok(Some(c.a2(&c.sf2(f, z, &c.one()), &rest)));
    }
    let (_, exponent) = c.leadterm(m, x, None, &c.zero())?;
    if !t(&exponent, Fact::Positive) {
        return Ok(None);
    }
    let count = c.to_int(&c.ceiling_(&c.div_(n, &exponent))?)?;
    let (sine, cosine) = (c.sf1(Func::Sin, z), c.sf1(Func::Cos, z));
    let half = c.ratq(if f == Func::EllipticF { 1 } else { -1 }, 2);
    // The integral of sin(t)**(2*k) from 0 to z.
    let mut integral = z.clone();
    let mut terms = vec![];
    for k in 0..count {
        if k > 0 {
            let part = c.m2(&c.pow_(&sine, &c.int(2 * k - 1)), &cosine);
            integral = c.expand_(&c.div_(
                &c.sub_(&c.m2(&c.int(2 * k - 1), &integral), &part),
                &c.int(2 * k),
            ));
        }
        terms.push(c.div_(
            &c.mul_(vec![
                c.sf2(Func::RisingFactorial, &half, &c.int(k)),
                integral.clone(),
                c.pow_(m, &c.int(k)),
            ]),
            &c.fact_int(k),
        ));
    }
    let sum = c.eval_nseries(&c.add_(terms), x, n, logx, &c.zero())?;
    Ok(Some(c.a2(&sum, &rest)))
}
