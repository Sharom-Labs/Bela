//! `_laplace_rule_trig`: trigonometric and hyperbolic factors written as
//! sums of exponentials, whose complex conjugate and real symmetric poles
//! are collected again (`_laplace_trig_split`, `_laplace_trig_expsum`,
//! `_laplace_trig_ltex`).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Lt;
use crate::Result;
use crate::assume::Fact;
use crate::build::power_options::Combine;
use crate::expr::{Expr, Func, Special};
use crate::rewrite::Target;
use bela_solvers::ode_helpers as u;

/// `{'k': k, 'a': a, re: re(a), im: im(a)}`: the term `k*exp(a*t)`.
#[derive(Clone)]
pub(crate) struct ExpTerm {
    k: Expr,
    a: Expr,
    re: Expr,
    im: Expr,
}

fn has_trig(e: &Expr, with_exp: bool) -> bool {
    u::has_where(e, |n| {
        matches!(n.node(), crate::expr::Node::Func(f, _)
            if matches!(f, Func::Sin | Func::Cos | Func::Sinh | Func::Cosh)
                || (with_exp && *f == Func::Exp))
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceTrigContextInternal {
    /// `_laplace_trig_split(fn)`.
    fn laplace_trig_split(&self, f: &Expr) -> (Expr, Expr);
    /// `_laplace_trig_expsum(f, t)`.
    fn laplace_trig_expsum(&self, f: &Expr, t: &Expr) -> Result<(Vec<ExpTerm>, Vec<Expr>)>;
    /// `_simpc(coeffs)` of `_laplace_trig_ltex`.
    fn laplace_simpc(&self, coeffs: Vec<Expr>) -> Result<Vec<Expr>>;
    /// `n/d` for the coefficient lists of `n` and `d` (highest first).
    fn laplace_ratpoly(&self, nc: Vec<Expr>, dc: Vec<Expr>, s: &Expr) -> Result<Expr>;
    /// `_laplace_trig_ltex(xm, t, s)`.
    fn laplace_trig_ltex(&self, xm: Vec<ExpTerm>, s: &Expr) -> Result<(Expr, Expr)>;
    /// `_laplace_rule_trig(fn, t_, s)`.
    fn laplace_rule_trig(&self, f: &Expr, t_: &Expr, s: &Expr) -> Result<Option<Lt>>;
}

impl TransformsLaplaceTrigContextInternal for crate::Context {
    fn laplace_trig_split(&self, f: &Expr) -> (Expr, Expr) {
        let mut trigs = vec![];
        let mut other = vec![];
        for term in u::mul_args(self, f) {
            if has_trig(&term, true) {
                trigs.push(term);
            } else {
                other.push(term);
            }
        }
        (self.mul_(trigs), self.mul_(other))
    }
    fn laplace_trig_expsum(&self, f: &Expr, t: &Expr) -> Result<(Vec<ExpTerm>, Vec<Expr>)> {
        let c1 = u::wild(self, "c1", std::slice::from_ref(t))?;
        let c0 = u::wild(self, "c0", std::slice::from_ref(t))?;
        let p = u::wild(self, "p", std::slice::from_ref(t))?;
        let mut xm = vec![];
        let mut xn = vec![];
        let x1 = self.expand(&self.rewrite(f, Target::Exp)?)?;
        let pat = self.mul_(vec![
            p.clone(),
            u::exp(
                self,
                &self.add_(vec![self.mul_(vec![c1.clone(), t.clone()]), c0.clone()]),
            )?,
        ]);
        for term in u::add_args(self, &x1) {
            if !u::has(&term, t) {
                xm.push(ExpTerm {
                    k: term,
                    a: self.zero(),
                    re: self.zero(),
                    im: self.zero(),
                });
                continue;
            }
            let term =
                self.laplace_deep_collect(&self.powsimp(&term, false, Combine::Exp, false), t)?;
            if let Some(r) = u::mtch(self, &term, &pat)? {
                let rc1 = u::get0(self, &r, &c1);
                xm.push(ExpTerm {
                    k: self.mul_(vec![
                        u::get0(self, &r, &p),
                        u::exp(self, &u::get0(self, &r, &c0))?,
                    ]),
                    re: self.func(Func::Re, std::slice::from_ref(&rc1))?,
                    im: self.func(Func::Im, std::slice::from_ref(&rc1))?,
                    a: rc1,
                });
            } else {
                xn.push(term);
            }
        }
        Ok((xm, xn))
    }
    fn laplace_simpc(&self, coeffs: Vec<Expr>) -> Result<Vec<Expr>> {
        let i = self.special(Special::ImaginaryUnit);
        coeffs
            .into_iter()
            .map(|c| {
                let (re, im) = self.as_real_imag_pub(&c)?;
                if u::has_func(&re, Func::Im) {
                    self.rewrite(&c, Target::Cos)
                } else {
                    self.rewrite(
                        &self.add_(vec![re, self.mul_(vec![i.clone(), im])]),
                        Target::Cos,
                    )
                }
            })
            .collect()
    }
    fn laplace_ratpoly(&self, nc: Vec<Expr>, dc: Vec<Expr>, s: &Expr) -> Result<Expr> {
        let poly = |cs: Vec<Expr>| {
            let len = cs.len() as i64;
            self.add_(
                cs.into_iter()
                    .enumerate()
                    .map(|(k, x)| self.mul_(vec![x, self.pow_(s, &self.int(len - 1 - k as i64))]))
                    .collect(),
            )
        };
        let n = poly(self.laplace_simpc(nc)?);
        let d = poly(dc);
        Ok(self.div_(&n, &d))
    }
    fn laplace_trig_ltex(&self, mut xm: Vec<ExpTerm>, s: &Expr) -> Result<(Expr, Expr)> {
        let c = self;
        let i = c.special(Special::ImaginaryUnit);
        let zero = c.zero();
        let one = c.one();
        let mut results = vec![];
        let mut planes = vec![];
        let abs = |x: &Expr| c.func(Func::Abs, std::slice::from_ref(x));
        while let Some(t1) = xm.pop() {
            let mut i_imagsym = None;
            let mut i_realsym = None;
            let mut i_pointsym = None;
            for (k, x) in xm.iter().enumerate() {
                let real_eq = t1.re == x.re;
                let realsym = t1.re == c.neg_(&x.re);
                let imag_eq = t1.im == x.im;
                let imagsym = t1.im == c.neg_(&x.im);
                if realsym && imagsym && t1.re != zero && t1.im != zero {
                    i_pointsym = Some(k);
                } else if realsym && imag_eq && t1.re != zero {
                    i_realsym = Some(k);
                } else if real_eq && imagsym && t1.im != zero {
                    i_imagsym = Some(k);
                }
            }
            let (a, k0, a_r, a_i) = (&t1.a, &t1.k, &t1.re, &t1.im);
            if let (Some(ii), Some(ir), Some(ip)) = (i_imagsym, i_realsym, i_pointsym) {
                let (k1, k2, k3) = (&xm[ii].k, &xm[ir].k, &xm[ip].k);
                let ai2 = a_i.powi(2);
                let nc = vec![
                    k0 + k1 + k2 + k3,
                    a * (k0 + k1 - k2 - k3) - 2 * &i * a_i * k1 + 2 * &i * a_i * k2,
                    a.powi(2) * (-k0 - k1 - k2 - k3)
                        + a * (4 * &i * a_i * k0 + 4 * &i * a_i * k3)
                        + 4 * &ai2 * k0
                        + 4 * &ai2 * k3,
                    a.powi(3) * (-k0 - k1 + k2 + k3)
                        + a.powi(2)
                            * (4 * &i * a_i * k0 + 2 * &i * a_i * k1
                                - 2 * &i * a_i * k2
                                - 4 * &i * a_i * k3)
                        + a * (4 * &ai2 * k0 - 4 * &ai2 * k3),
                ];
                let dc = vec![
                    one.clone(),
                    zero.clone(),
                    2 * &ai2 - 2 * a_r.powi(2),
                    zero.clone(),
                    a_i.powi(4) + 2 * &ai2 * a_r.powi(2) + a_r.powi(4),
                ];
                results.push(c.laplace_ratpoly(nc, dc, s)?);
                planes.push(abs(&c.func(Func::Re, std::slice::from_ref(a))?)?);
                let mut pop = [ii, ir, ip];
                pop.sort_unstable_by(|x, y| y.cmp(x));
                for k in pop {
                    xm.remove(k);
                }
            } else if let Some(ii) = i_imagsym {
                let k1 = &xm[ii].k;
                let nc = vec![k0 + k1, -(a * k0) - a * k1 + 2 * &i * a_i * k0];
                let dc = vec![one.clone(), -2 * a_r, a_i.powi(2) + a_r.powi(2)];
                results.push(c.laplace_ratpoly(nc, dc, s)?);
                planes.push(a_r.clone());
                xm.remove(ii);
            } else if let Some(ir) = i_realsym {
                let k2 = &xm[ir].k;
                let nc = vec![k0 + k2, a * k0 - a * k2 - 2 * &i * a_i * k0];
                let dc = vec![one.clone(), -2 * &i * a_i, -a_i.powi(2) - a_r.powi(2)];
                results.push(c.laplace_ratpoly(nc, dc, s)?);
                planes.push(abs(a_r)?);
                xm.remove(ir);
            } else if let Some(ip) = i_pointsym {
                let k3 = &xm[ip].k;
                let nc = vec![k0 + k3, a * (k0 - k3)];
                let dc = vec![one.clone(), zero.clone(), -a.powi(2)];
                results.push(c.laplace_ratpoly(nc, dc, s)?);
                planes.push(abs(a_r)?);
                xm.remove(ip);
            } else {
                results.push(c.div_(k0, &c.sub_(s, a)));
                planes.push(a_r.clone());
            }
        }
        Ok((c.add_(results), c.func(Func::Max, &planes)?))
    }
    fn laplace_rule_trig(&self, f: &Expr, t_: &Expr, s: &Expr) -> Result<Option<Lt>> {
        let t = self.dummy(Some("t"), &[(Fact::Real, true)], None)?;
        if !has_trig(f, false) {
            return Ok(None);
        }
        let (fp, gp) = self.laplace_trig_split(&self.xreplace1(f, t_, &t));
        let (xm, xn) = self.laplace_trig_expsum(&fp, &t)?;
        if !xn.is_empty() {
            return Ok(None);
        }
        if !u::has(&gp, &t) {
            let (r, p) = self.laplace_trig_ltex(xm, s)?;
            return Ok(Some((
                self.mul_(vec![gp, r]),
                p,
                self.special(Special::True),
            )));
        }
        // After a shift or a scaling `s` is an expression such as `s + 1`.
        // The transform can hold it expanded, `s/2 + 1/2`, where it isn't
        // found again: transform to a symbol, and put each frequency in.
        let frequency = if bela_solvers::util::is_symbol(s) {
            s.clone()
        } else {
            self.dummy(Some("s"), &[], None)?
        };
        let (big_g, g_plane, g_cond) = self.laplace_transform_(&gp, &t, &frequency, false)?;
        let mut results = vec![];
        let mut planes = vec![];
        for x1 in xm {
            results.push(self.mul_(vec![
                x1.k.clone(),
                self.subs(&big_g, &frequency, &self.sub_(s, &x1.a))?,
            ]));
            planes.push(self.add_(vec![
                g_plane.clone(),
                self.func(Func::Re, std::slice::from_ref(&x1.a))?,
            ]));
        }
        Ok(Some((
            // `t` is the variable of unevaluated transforms too.
            self.xreplace1(&self.add_(results), &t, t_),
            self.func(Func::Max, &planes)?,
            g_cond,
        )))
    }
}
