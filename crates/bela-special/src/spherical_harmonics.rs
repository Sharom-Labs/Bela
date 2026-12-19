//! The spherical harmonics `Ynm` and `Znm`
//! (`sympy/functions/special/spherical_harmonics.py`; `Ynm_c` is the
//! conjugate of `Ynm`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Result;
use crate::expr::{Expr, Func};
use crate::hash::ExprMap;
use bela_core::rewrite::Target;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SphericalHarmonicsContextInternal {
    /// `exp(-2*I*m*phi)`.
    fn ynm_phase(&self, m: &Expr, phi: &Expr) -> Expr;
    fn ynm(&self, n: &Expr, m: &Expr, theta: &Expr, phi: &Expr) -> Expr;
    /// `Ynm.eval(n, m, theta, phi)`: the signs of `m`, `theta` and `phi`
    /// come out.
    fn eval_ynm(&self, n: &Expr, m: &Expr, theta: &Expr, phi: &Expr) -> Option<Expr>;
    /// `Znm.eval(n, m, theta, phi)`: the real spherical harmonic in terms
    /// of `Ynm` and its conjugate, by the sign of `m`.
    fn eval_znm(&self, n: &Expr, m: &Expr, theta: &Expr, phi: &Expr) -> Option<Expr>;
    /// `sqrt((2*n + 1)/(4*pi)*factorial(n - m)/factorial(n + m))`.
    fn ynm_norm(&self, n: &Expr, m: &Expr) -> Expr;
    /// `Ynm._eval_expand_func()`.
    fn ynm_expand_func(&self, a: &[Expr]) -> Option<Expr>;
    /// `Ynm.fdiff(i + 1)`: in `theta` and `phi`.
    fn ynm_fdiff(&self, a: &[Expr], i: usize) -> Option<Expr>;
    /// `Ynm._eval_conjugate()`: `S.NegativeOne**m * Ynm(n, -m, theta, phi)`.
    fn ynm_conjugate(&self, a: &[Expr]) -> Expr;
    /// The rewrites of `Ynm` as a polynomial (its `expand(func=True)`) and
    /// in terms of `cos` (and `sin`, through `cos`).
    fn ynm_rewrite(&self, e: &Expr, a: &[Expr], t: Target) -> Result<Option<Expr>>;
}

impl SphericalHarmonicsContextInternal for crate::Context {
    fn ynm_phase(&self, m: &Expr, phi: &Expr) -> Expr {
        let t = self.mul_(vec![self.int(-2), self.i_unit(), m.clone(), phi.clone()]);
        self.exp1(&t)
    }
    fn ynm(&self, n: &Expr, m: &Expr, theta: &Expr, phi: &Expr) -> Expr {
        self.sfn(
            Func::Ynm,
            &[n.clone(), m.clone(), theta.clone(), phi.clone()],
        )
    }
    fn eval_ynm(&self, n: &Expr, m: &Expr, theta: &Expr, phi: &Expr) -> Option<Expr> {
        if self.could_extract_minus_sign(m) {
            // S.NegativeOne**m * exp(-2*I*m*phi) * Ynm(n, m, theta, phi), m = -m
            let m = self.neg_(m);
            let s = self.m2(&self.pow_(&self.int(-1), &m), &self.ynm_phase(&m, phi));
            return Some(self.m2(&s, &self.ynm(n, &m, theta, phi)));
        }
        if self.could_extract_minus_sign(theta) {
            return Some(self.ynm(n, m, &self.neg_(theta), phi));
        }
        if self.could_extract_minus_sign(phi) {
            let phi = self.neg_(phi);
            return Some(self.m2(&self.ynm_phase(m, &phi), &self.ynm(n, m, theta, &phi)));
        }
        None
    }
    fn eval_znm(&self, n: &Expr, m: &Expr, theta: &Expr, phi: &Expr) -> Option<Expr> {
        let fm = facts(m);
        let y = || self.ynm(n, m, theta, phi);
        let yc = || self.conjugate_(&y());
        let sqrt2 = self.sqrt1(&self.int(2));
        if fm.positive() == Some(true) {
            Some(self.div_(&self.a2(&y(), &yc()), &sqrt2))
        } else if fm.zero() == Some(true) {
            Some(y())
        } else if fm.negative() == Some(true) {
            let d = self.m2(&sqrt2, &self.i_unit());
            Some(self.div_(&self.sub_(&y(), &yc()), &d))
        } else {
            None
        }
    }
    fn ynm_norm(&self, n: &Expr, m: &Expr) -> Expr {
        let t = self.div_(
            &self.a2(&self.m2(&self.int(2), n), &self.one()),
            &self.m2(&self.int(4), &self.pi_()),
        );
        let t = self.m2(&t, &self.sf1(Func::Factorial, &self.sub_(n, m)));
        let t = self.div_(&t, &self.sf1(Func::Factorial, &self.a2(n, m)));
        self.sqrt1(&t)
    }
    fn ynm_expand_func(&self, a: &[Expr]) -> Option<Expr> {
        let (n, m, theta, phi) = (&a[0], &a[1], &a[2], &a[3]);
        let ct = self.sf1(Func::Cos, theta);
        let rv = self.m2(
            &self.m2(
                &self.ynm_norm(n, m),
                &self.exp1(&self.mul_(vec![self.i_unit(), m.clone(), phi.clone()])),
            ),
            &self.sfn(Func::AssocLegendre, &[n.clone(), m.clone(), ct.clone()]),
        );
        // rv.subs(sqrt(-cos(theta)**2 + 1), sin(theta))
        let old = self.sqrt1(&self.sub_(&self.one(), &self.sqr(&ct)));
        self.subs_(&rv, &old, &self.sf1(Func::Sin, theta)).ok()
    }
    fn ynm_fdiff(&self, a: &[Expr], i: usize) -> Option<Expr> {
        let (n, m, theta, phi) = (&a[0], &a[1], &a[2], &a[3]);
        let one = self.one();
        Some(match i {
            // m*cot(theta)*Ynm(n, m, theta, phi)
            //     + sqrt((n - m)*(n + m + 1))*exp(-I*phi)*Ynm(n, m + 1, theta, phi)
            2 => {
                let t1 = self.mul_(vec![
                    m.clone(),
                    self.sf1(Func::Cot, theta),
                    self.ynm(n, m, theta, phi),
                ]);
                let r = self.sqrt1(&self.m2(&self.sub_(n, m), &self.a2(&self.a2(n, m), &one)));
                let t2 = self.mul_(vec![
                    r,
                    self.exp1(&self.neg_(&self.m2(&self.i_unit(), phi))),
                    self.ynm(n, &self.a2(m, &one), theta, phi),
                ]);
                self.a2(&t1, &t2)
            }
            // I*m*Ynm(n, m, theta, phi)
            3 => self.mul_(vec![self.i_unit(), m.clone(), self.ynm(n, m, theta, phi)]),
            _ => return None,
        })
    }
    fn ynm_conjugate(&self, a: &[Expr]) -> Expr {
        let (n, m, theta, phi) = (&a[0], &a[1], &a[2], &a[3]);
        self.m2(
            &self.pow_(&self.int(-1), m),
            &self.ynm(n, &self.neg_(m), theta, phi),
        )
    }
    fn ynm_rewrite(&self, e: &Expr, a: &[Expr], t: Target) -> Result<Option<Expr>> {
        let expanded = || -> Result<Expr> { self.expand_func(e, true) };
        Ok(match t {
            Target::Polynomial => Some(expanded()?),
            Target::Sin => Some(self.rewrite(e, Target::Cos)?),
            Target::Cos => {
                // simplify(trigsimp(simplify(expand_func(self)).xreplace(
                //     {Abs(sin(theta)): sin(theta)})))
                let term = self.simplify(&expanded()?, SimplifyOpts::default())?;
                let st = self.sf1(Func::Sin, &a[2]);
                let mut map = ExprMap::default();
                map.insert(self.sf1(Func::Abs, &st), st);
                let term = self.xreplace_one(&term, &map);
                let term = self.trigsimp(&term, "matching", false)?;
                Some(self.simplify(&term, SimplifyOpts::default())?)
            }
            _ => None,
        })
    }
}
