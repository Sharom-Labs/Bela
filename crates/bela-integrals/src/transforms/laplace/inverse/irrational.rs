//! `_inverse_laplace_irrational`: products of powers of `a*s**m + b`
//! (Bateman's section 5.3, irrational algebraic functions).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Ilt;
use crate::assume::{Fact, ask};
use crate::expr::{Compound, Expr, Func, Special};
use crate::{Error, Result};
use bela_solvers::ode_helpers as u;

/// The match of `(a*s**m + b)**n`.
#[derive(Clone)]
pub(crate) struct Term {
    a: Expr,
    b: Expr,
    m: Expr,
    n: Expr,
}

fn pos(e: &Expr) -> bool {
    ask(e, Fact::Positive) == Some(true)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceInverseIrrationalContextInternal {
    /// `sorted(terms, key=lambda x: (x[n], x[b] != 0, x[b]))`; an error when
    /// an order is undecided.
    fn ilt_sort_terms(&self, terms: Vec<Term>) -> Result<Vec<Term>>;
    /// `_inverse_laplace_irrational(fn, s, t, plane)`.
    fn inverse_laplace_irrational(&self, fun: &Expr, s: &Expr, t: &Expr) -> Result<Option<Ilt>>;
}

impl TransformsLaplaceInverseIrrationalContextInternal for crate::Context {
    fn ilt_sort_terms(&self, terms: Vec<Term>) -> Result<Vec<Term>> {
        let lt = |x: &Expr, y: &Expr| -> Result<bool> {
            super::super::prog::truth(&self.relational(Compound::StrictLessThan, x, y)?)
        };
        let less = |p: &Term, q: &Term| -> Result<bool> {
            if p.n != q.n {
                return lt(&p.n, &q.n);
            }
            let (pb, qb) = (!p.b.is_zero(), !q.b.is_zero());
            if pb != qb {
                return Ok(!pb & qb);
            }
            if p.b != q.b {
                return lt(&p.b, &q.b);
            }
            Ok(false)
        };
        let mut v = terms;
        for k in 1..v.len() {
            let mut j = k;
            while j > 0 && less(&v[j], &v[j - 1])? {
                v.swap(j, j - 1);
                j -= 1;
            }
        }
        Ok(v)
    }
    fn inverse_laplace_irrational(&self, fun: &Expr, s: &Expr, t: &Expr) -> Result<Option<Ilt>> {
        let c = self;
        let w = |n: &str| u::wild(c, n, std::slice::from_ref(s));
        let (wa, wb, wm, wn) = (w("a")?, w("b")?, w("m")?, w("n")?);
        let fa = if matches!(fun.node(), crate::expr::Node::Mul(_)) {
            crate::display::order::ordered_factors(fun)
        } else {
            vec![fun.clone()]
        };
        let pat = (&wa * s.pow(&wm) + &wb).pow(&wn);
        let mut ma = vec![];
        for x in &fa {
            let Some(m) = u::mtch(c, x, &pat)? else {
                return Ok(None);
            };
            ma.push(Term {
                a: u::get0(c, &m, &wa),
                b: u::get0(c, &m, &wb),
                m: u::get0(c, &m, &wm),
                n: u::get0(c, &m, &wn),
            });
        }
        let constants = c.one();
        let mut zeros = vec![];
        let mut poles = vec![];
        let mut rest = vec![];
        for term in ma {
            if term.a.is_zero() {
                return Ok(None);
            }
            // (a*s**m + b)**n is a**n*(s**m + b/a)**n for a fractional n only
            // if a is positive.
            if ask(&term.n, Fact::Integer) != Some(true) && !pos(&term.a) {
                return Ok(None);
            }
            if pos(&term.n) {
                zeros.push(term);
            } else if ask(&term.n, Fact::Negative) == Some(true) {
                poles.push(term);
            } else {
                rest.push(term);
            }
        }
        if !rest.is_empty() {
            return Ok(None);
        }
        let (poles, zeros) = match (self.ilt_sort_terms(poles), self.ilt_sort_terms(zeros)) {
            (Ok(p), Ok(z)) => (p, z),
            (Err(Error::RelationalTruth(_)), _) | (_, Err(Error::RelationalTruth(_))) => {
                return Ok(None);
            }
            (Err(e), _) | (_, Err(e)) => return Err(e),
        };
        let i = |v: i64| c.int(v);
        let half = u::rat(c, 1, 2);
        let r32 = u::rat(c, 3, 2);
        let pi = c.special(Special::Pi);
        let sqrt = |x: &Expr| x.sqrt();
        let exp = |x: Expr| x.exp();
        let erf = |x: Expr| c.func(Func::Erf, &[x]);
        let erfc = |x: Expr| c.func(Func::Erfc, &[x]);
        let st = sqrt(t);
        let spi = sqrt(&pi);
        let is = |x: &Expr, v: i64| *x == i(v);
        let is_half = |x: &Expr| *x == half;
        let mut result: Option<Expr> = None;

        if poles.len() == 1 && zeros.is_empty() {
            let p0 = &poles[0];
            if is(&p0.n, -1) && is_half(&p0.m) {
                let a_ = &p0.b / &p0.a;
                let k_ = 1 / &p0.a * &constants;
                if pos(&a_) {
                    result =
                        Some(&k_ / &spi / &st - &k_ * &a_ * exp(a_.powi(2) * t) * erfc(&a_ * &st)?);
                }
            } else if is(&p0.n, -2) && is_half(&p0.m) {
                let a_ = &p0.b / &p0.a;
                let k_ = 1 / p0.a.powi(2) * &constants;
                if pos(&a_) {
                    result = Some(
                        &k_ * ((1 + 2 * a_.powi(2) * t) * exp(a_.powi(2) * t) * erfc(&a_ * &st)?
                            - 2 / spi.clone() * &a_ * &st),
                    );
                }
            } else if is(&p0.n, -3) && is_half(&p0.m) {
                let a_ = &p0.b / &p0.a;
                let k_ = 1 / p0.a.powi(3) * &constants;
                if pos(&a_) {
                    result = Some(
                        &k_ * (2 / spi.clone() * (a_.powi(2) * t + 1) * &st
                            - &a_
                                * t
                                * exp(a_.powi(2) * t)
                                * (2 * a_.powi(2) * t + 3)
                                * erfc(&a_ * &st)?),
                    );
                }
            } else if is(&p0.n, -4) && is_half(&p0.m) {
                let a_ = &p0.b / &p0.a;
                let k_ = 1 / p0.a.powi(4) * &constants / 3;
                if pos(&a_) {
                    result = Some(
                        &k_ * (t
                            * (4 * a_.powi(4) * t.powi(2) + 12 * a_.powi(2) * t + 3)
                            * exp(a_.powi(2) * t)
                            * erfc(&a_ * &st)?
                            - 2 / spi.clone() * &a_ * t.pow(&r32) * (2 * a_.powi(2) * t + 5)),
                    );
                }
            } else if p0.n == -&half && is(&p0.m, 2) {
                let a_ = sqrt(&(&p0.b / &p0.a));
                let k_ = 1 / sqrt(&p0.a) * &constants;
                result = Some(&k_ * c.func(Func::Besselj, &[i(0), &a_ * t])?);
            }
        } else if poles.len() == 1 && zeros.len() == 1 {
            let (p0, z0) = (&poles[0], &zeros[0]);
            if is(&p0.n, -3) && is_half(&p0.m) && is_half(&z0.n) && z0.m.is_one() && z0.b.is_zero()
            {
                let a_ = &p0.b / &p0.a;
                let k_ = sqrt(&z0.a) / p0.a.powi(3) * &constants;
                result = Some(
                    &k_ * ((2 * a_.powi(4) * t.powi(2) + 5 * a_.powi(2) * t + 1)
                        * exp(a_.powi(2) * t)
                        * erfc(&a_ * &st)?
                        - 2 / spi.clone() * &a_ * (a_.powi(2) * t + 2) * &st),
                );
            }
            if is(&p0.n, -1) && p0.m.is_one() && is_half(&z0.n) && z0.m.is_one() {
                let a_ = &z0.b / &z0.a;
                let b_ = &p0.b / &p0.a;
                let k_ = sqrt(&z0.a) / &p0.a * &constants;
                result = Some(
                    &k_ * (exp(-(&a_ * t)) / &st / &spi
                        + sqrt(&(&a_ - &b_)) * exp(-(&b_ * t)) * erf(sqrt(&(&a_ - &b_)) * &st)?),
                );
            }
        } else if poles.len() == 2 && zeros.is_empty() {
            let (p0, p1) = (&poles[0], &poles[1]);
            if is(&p0.n, -1) && p0.m.is_one() && p1.n == -&half && p1.m.is_one() && p1.b.is_zero() {
                let a_ = -(&p0.b / &p0.a);
                let k_ = 1 / sqrt(&p1.a) / &p0.a * &constants;
                if pos(&a_) {
                    result = Some(&k_ / sqrt(&a_) * exp(&a_ * t) * erf(sqrt(&a_) * &st)?);
                }
            } else if is(&p0.n, -1)
                && p0.m.is_one()
                && p0.b.is_zero()
                && is(&p1.n, -1)
                && is_half(&p1.m)
            {
                let a_ = &p1.b / &p1.a;
                let k_ = 1 / &p0.a / &p1.a / &a_ * &constants;
                if pos(&a_) {
                    result = Some(&k_ * (1 - exp(a_.powi(2) * t) * erfc(&a_ * &st)?));
                }
            } else if is(&p0.n, -1)
                && is_half(&p0.m)
                && p1.n == -&half
                && p1.m.is_one()
                && p1.b.is_zero()
            {
                let a_ = &p0.b / &p0.a;
                let k_ = 1 / (&p0.a * sqrt(&p1.a)) * &constants;
                if pos(&a_) {
                    result = Some(&k_ * exp(a_.powi(2) * t) * erfc(&a_ * &st)?);
                }
            } else if p0.n == -&r32
                && p0.m.is_one()
                && p0.b.is_zero()
                && is(&p1.n, -1)
                && is_half(&p1.m)
            {
                let a_ = &p1.b / &p1.a;
                let k_ = 1 / (p0.a.pow(&r32) * &p1.a) / a_.powi(2) * &constants;
                if pos(&a_) {
                    result = Some(
                        &k_ * (2 / spi.clone() * &a_ * &st
                            + exp(a_.powi(2) * t) * erfc(&a_ * &st)?
                            - 1),
                    );
                }
            } else if is(&p0.n, -2)
                && is_half(&p0.m)
                && is(&p1.n, -1)
                && p1.m.is_one()
                && p1.b.is_zero()
            {
                let a_sq = &p0.b / &p0.a;
                let a_ = a_sq.powi(2);
                let k_ = 1 / p0.a.powi(2) / &p1.a * &constants;
                if pos(&a_sq) {
                    result = Some(
                        &k_ * (1 / &a_ + (2 * t - 1 / &a_) * exp(&a_ * t) * erfc(sqrt(&a_) * &st)?
                            - 2 / spi.clone() / sqrt(&a_) * &st),
                    );
                }
            } else if is(&p0.n, -2)
                && is_half(&p0.m)
                && p1.n == -&half
                && p1.m.is_one()
                && p1.b.is_zero()
            {
                let a_ = &p0.b / &p0.a;
                let k_ = 1 / p0.a.powi(2) / sqrt(&p1.a) * &constants;
                if pos(&a_) {
                    result = Some(
                        &k_ * (2 / spi.clone() * &st
                            - 2 * &a_ * t * exp(a_.powi(2) * t) * erfc(&a_ * &st)?),
                    );
                }
            } else if is(&p0.n, -3)
                && is_half(&p0.m)
                && p1.n == -&half
                && p1.m.is_one()
                && p1.b.is_zero()
            {
                let a_ = &p0.b / &p0.a;
                let k_ = &constants / sqrt(&p1.a) / p0.a.powi(3);
                result = Some(
                    &k_ * ((2 * a_.powi(2) * t + 1) * t * exp(a_.powi(2) * t) * erfc(&a_ * &st)?
                        - 2 / spi.clone() * &a_ * t.pow(&r32)),
                );
            } else if is(&p0.n, -1) && p0.m.is_one() && p1.n == -&half && p1.m.is_one() {
                let a_ = &p0.b / &p0.a;
                let b_ = &p1.b / &p1.a;
                let k_ = &constants / sqrt(&p1.a) / &p0.a;
                result = Some(
                    &k_ * (1 / sqrt(&(&b_ - &a_))
                        * exp(-(&a_ * t))
                        * erf(sqrt(&(&b_ - &a_)) * &st)?),
                );
            }
        } else if poles.len() == 2 && zeros.len() == 1 {
            let (p0, p1, z0) = (&poles[0], &poles[1], &zeros[0]);
            if is(&p0.n, -1)
                && p0.m.is_one()
                && is(&p1.n, -1)
                && is_half(&p1.m)
                && is_half(&z0.n)
                && z0.m.is_one()
                && z0.b.is_zero()
            {
                let a_sq = &p1.b / &p1.a;
                let a_ = a_sq.powi(2);
                let b_ = -(&p0.b / &p0.a);
                if pos(&a_sq) && pos(&b_) && a_ != b_ {
                    let k_ = sqrt(&z0.a) / &p0.a / &p1.a / (&a_ - &b_) * &constants;
                    result = Some(
                        &k_ * (&a_ * exp(&a_ * t) * erfc(sqrt(&a_) * &st)?
                            + sqrt(&a_) * sqrt(&b_) * exp(&b_ * t) * erf(sqrt(&b_) * &st)?
                            - &b_ * exp(&b_ * t)),
                    );
                }
            } else if is(&p0.n, -1)
                && p0.m.is_one()
                && p0.b.is_zero()
                && is(&p1.n, -1)
                && is_half(&p1.m)
                && z0.n.is_one()
                && is_half(&z0.m)
            {
                let a_num = &z0.b / &z0.a;
                let a_ = &p1.b / &p1.a;
                if (&a_ + &a_num).is_zero() {
                    let k_ = &z0.a / &p0.a / &p1.a * &constants;
                    result = Some(&k_ * (2 * exp(a_.powi(2) * t) * erfc(&a_ * &st)? - 1));
                }
            } else if is(&p1.n, -1)
                && p1.m.is_one()
                && p1.b.is_zero()
                && is(&p0.n, -2)
                && is_half(&p0.m)
                && is(&z0.n, 2)
                && is_half(&z0.m)
            {
                let a_num = &z0.b / &z0.a;
                let a_ = &p0.b / &p0.a;
                if (&a_ + &a_num).is_zero() {
                    let k_ = z0.a.powi(2) / &p1.a / p0.a.powi(2) * &constants;
                    result = Some(
                        &k_ * (1 + 8 * a_.powi(2) * t * exp(a_.powi(2) * t) * erfc(&a_ * &st)?
                            - 8 / spi.clone() * &a_ * &st),
                    );
                }
            } else if is(&p1.n, -1)
                && p1.m.is_one()
                && p1.b.is_zero()
                && is(&p0.n, -3)
                && is_half(&p0.m)
                && is(&z0.n, 3)
                && is_half(&z0.m)
            {
                let a_num = &z0.b / &z0.a;
                let a_ = &p0.b / &p0.a;
                if (&a_ + &a_num).is_zero() {
                    let k_ = z0.a.powi(3) / &p1.a / p0.a.powi(3) * &constants;
                    result = Some(
                        &k_ * (2
                            * (8 * a_.powi(4) * t.powi(2) + 8 * a_.powi(2) * t + 1)
                            * exp(a_.powi(2) * t)
                            * erfc(&a_ * &st)?
                            - 8 / spi.clone() * &a_ * &st * (2 * a_.powi(2) * t + 1)
                            - 1),
                    );
                }
            }
        } else if poles.len() == 3 && zeros.is_empty() {
            let (p0, p1, p2) = (&poles[0], &poles[1], &poles[2]);
            if is(&p0.n, -1)
                && p0.b.is_zero()
                && p0.m.is_one()
                && is(&p1.n, -1)
                && p1.m.is_one()
                && p2.n == -&half
                && p2.m.is_one()
                && p2.b.is_zero()
            {
                let a_ = -(&p1.b / &p1.a);
                let k_ = 1 / &p0.a / &p1.a / sqrt(&p2.a) * &constants;
                if pos(&a_) {
                    result = Some(
                        &k_ * (a_.pow(&-&r32) * exp(&a_ * t) * erf(sqrt(&a_) * &st)?
                            - 2 / &a_ / spi.clone() * &st),
                    );
                }
            } else if is(&p0.n, -1)
                && p0.m.is_one()
                && is(&p1.n, -1)
                && is_half(&p1.m)
                && p2.n == -&half
                && p2.m.is_one()
                && p2.b.is_zero()
            {
                let a_sq = &p1.b / &p1.a;
                let a_ = a_sq.powi(2);
                let b_ = -(&p0.b / &p0.a);
                if pos(&a_sq) && pos(&b_) && a_ != b_ {
                    let k_ = &constants / &p0.a / &p1.a / sqrt(&p2.a) / (sqrt(&b_) * (&a_ - &b_));
                    result = Some(
                        &k_ * (sqrt(&b_) * exp(&a_ * t) * erfc(sqrt(&a_) * &st)?
                            + sqrt(&a_) * exp(&b_ * t) * erf(sqrt(&b_) * &st)?
                            - sqrt(&b_) * exp(&b_ * t)),
                    );
                }
            }
        }
        match result {
            None => Ok(None),
            Some(r) => Ok(Some((
                self.mul_(vec![self.heaviside1(t)?, r]),
                self.special(Special::True),
            ))),
        }
    }
}
