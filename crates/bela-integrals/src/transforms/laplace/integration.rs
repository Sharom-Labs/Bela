//! `_laplace_transform_integration`: the Laplace transform by integrating
//! `f*exp(-s*t)` from 0 to oo, its convergence conditions turned into a
//! half-plane and auxiliary conditions; and `_simplifyconds`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_logic::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::{Lt, is_relational, lts_gts};
use crate::assume::{Fact, ask};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::{Error, Result};
use bela_solvers::ode_helpers as u;

/// `And.make_args(e)` / `Or.make_args(e)`.
pub(crate) fn make_args(e: &Expr, k: Compound) -> Vec<Expr> {
    if u::is_kind(e, k) {
        u::args(e)
    } else {
        vec![e.clone()]
    }
}

fn is_abs(e: &Expr) -> bool {
    u::is_func(e, Func::Abs)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TransformsLaplaceIntegrationContext {
    /// `_simplifyconds(expr, s, a)`.
    fn laplace_simplifyconds(&self, expr: &Expr, s: &Expr, a: &Expr) -> Result<Expr>;
}

impl TransformsLaplaceIntegrationContext for crate::Context {
    fn laplace_simplifyconds(&self, expr: &Expr, s: &Expr, a: &Expr) -> Result<Expr> {
        if u::is_true(expr) || u::is_false(expr) {
            return Ok(expr.clone());
        }
        let expr = self.collect_abs(expr);
        let rel_args = |n: &Expr, k: Compound| -> Option<(Expr, Expr)> {
            match n.node() {
                Node::Compound(j, v) if *j == k => Some((v[0].clone(), v[1].clone())),
                _ => None,
            }
        };
        let step =
            |e: &Expr, k: Compound, f: &dyn Fn(&Expr, &Expr) -> Result<Expr>| -> Result<Expr> {
                if u::is_true(e) || u::is_false(e) {
                    return Ok(e.clone());
                }
                self.replace_walk(e, false, &mut |n: &Expr| match rel_args(n, k) {
                    Some((x, y)) => f(&x, &y).map(Some),
                    None => Ok(None),
                })
            };
        let expr = step(&expr, Compound::StrictLessThan, &|x, y| {
            self.laplace_replie(x, y, s, a)
        })?;
        let expr = step(&expr, Compound::StrictGreaterThan, &|x, y| {
            self.laplace_replie(y, x, s, a)
        })?;
        step(&expr, Compound::Unequality, &|x, y| {
            Ok(match self.laplace_bigger(x, y, s, a)? {
                Some(_) => self.special(Special::True),
                None => self.relational(Compound::Unequality, x, y)?,
            })
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceIntegrationContextInternal {
    /// `_laplace_transform_integration(f, t, s_, simplify=simplify)`.
    fn laplace_transform_integration(
        &self,
        f: &Expr,
        t: &Expr,
        s_: &Expr,
        simplify: bool,
    ) -> Result<Option<Lt>>;
    /// `process_conds(conds)` of `_laplace_transform_integration`.
    fn laplace_process_conds(
        &self,
        conds: &Expr,
        s: &Expr,
        t: &Expr,
    ) -> Result<Option<(Expr, Expr)>>;
    /// Whether two parts of the conjunction `cond` exclude each other, such as
    /// `a > 0` and `a < 0`, or it asks for a real number with another argument
    /// than 0 or `pi`: an integral with this condition has no value anywhere.
    fn is_contradictory(&self, cond: &Expr) -> bool;
    /// `replie(x, y)`: simplify `x < y`.
    fn laplace_replie(&self, x: &Expr, y: &Expr, s: &Expr, a: &Expr) -> Result<Expr>;
    /// `bigger(ex1, ex2)`: `Some(true)` only if `|ex1| > |ex2|`,
    /// `Some(false)` only if `|ex1| < |ex2|`.
    fn laplace_bigger(&self, ex1: &Expr, ex2: &Expr, s: &Expr, a: &Expr) -> Result<Option<bool>>;
}

impl TransformsLaplaceIntegrationContextInternal for crate::Context {
    fn laplace_transform_integration(
        &self,
        f: &Expr,
        t: &Expr,
        s_: &Expr,
        simplify: bool,
    ) -> Result<Option<Lt>> {
        let s = self.dummy(Some("s"), &[], None)?;
        if u::has_func(f, Func::DiracDelta) {
            return Ok(None);
        }
        let oo = self.special(Special::Infinity);
        let integrand = self.mul_(vec![
            f.clone(),
            u::exp(self, &self.neg_(&self.mul_(vec![s.clone(), t.clone()])))?,
        ]);
        let limits = self.tuple(&[t.clone(), self.zero(), oo.clone()])?;
        let big_f = crate::integral::exceptional::suspended(|| {
            self.integrate_limits(&integrand, &[limits])
        })?;
        if !u::has_integral(&big_f) {
            return Ok(Some((
                self.transform_simplify(&self.subs(&big_f, &s, s_)?, simplify)?,
                self.special(Special::NegativeInfinity),
                self.special(Special::True),
            )));
        }
        let Node::Func(Func::Piecewise, pieces) = big_f.node() else {
            return Ok(None);
        };
        let (mut big_f, cond) = (pieces[0].args()[0].clone(), pieces[0].args()[1].clone());
        if u::has_integral(&big_f) {
            return Ok(None);
        }

        let mut conds = vec![];
        for c in make_args(&cond, Compound::Or) {
            match self.laplace_process_conds(&c, &s, t)? {
                Some(x) if self.is_contradictory(&x.1) => {}
                Some(x) => conds.push(x),
                None => return Ok(None),
            }
        }
        let noo = self.special(Special::NegativeInfinity);
        let mut conds2: Vec<(Expr, Expr)> = conds
            .iter()
            .filter(|x| !u::is_false(&x.1) && x.0 != noo)
            .cloned()
            .collect();
        if conds2.is_empty() {
            conds2 = conds
                .iter()
                .filter(|x| !u::is_false(&x.1))
                .cloned()
                .collect();
        }
        // list(ordered(conds2))
        let mut tuples: Vec<Expr> = conds2
            .iter()
            .map(|(a, b)| self.tuple_(vec![a.clone(), b.clone()]))
            .collect();
        crate::order::ordered(&mut tuples);
        let mut conds: Vec<(Expr, Expr)> = tuples
            .into_iter()
            .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
            .collect();
        // conds.sort(key=lambda x: (-x[0], cnt(x[1])))
        let cnt = |e: &Expr| {
            if u::is_true(e) || u::is_false(e) {
                0
            } else {
                self.count_ops(e)
            }
        };
        let keys: Vec<(Expr, i64)> = conds.iter().map(|x| (self.neg_(&x.0), cnt(&x.1))).collect();
        let mut order: Vec<usize> = (0..conds.len()).collect();
        // stable insertion sort with Python's tuple comparison
        let lt = |i: usize, j: usize| -> Result<bool> {
            let (a, b) = (&keys[i], &keys[j]);
            if a.0 != b.0 {
                let r = self.relational(Compound::StrictLessThan, &a.0, &b.0)?;
                return super::prog::truth(&r);
            }
            Ok(a.1 < b.1)
        };
        for k in 1..order.len() {
            let mut j = k;
            while j > 0 {
                match lt(order[j], order[j - 1]) {
                    Ok(true) => order.swap(j, j - 1),
                    Ok(false) => break,
                    Err(Error::RelationalTruth(_)) => return Ok(None),
                    Err(e) => return Err(e),
                }
                j -= 1;
            }
        }
        conds = order.into_iter().map(|k| conds[k].clone()).collect();
        if conds.is_empty() {
            return Ok(None);
        }
        let (a, mut aux) = conds.swap_remove(0);
        if simplify {
            big_f = self.laplace_simplifyconds(&big_f, &s, &a)?;
            aux = self.laplace_simplifyconds(&aux, &s, &a)?;
        }
        Ok(Some((
            self.transform_simplify(&self.subs(&big_f, &s, s_)?, simplify)?,
            self.subs(&a, &s, s_)?,
            self.canonical_relationals(&self.subs(&aux, &s, s_)?)?,
        )))
    }
    fn laplace_process_conds(
        &self,
        conds: &Expr,
        s: &Expr,
        t: &Expr,
    ) -> Result<Option<(Expr, Expr)>> {
        let oo = self.special(Special::Infinity);
        let mut a = self.special(Special::NegativeInfinity);
        let mut aux = self.special(Special::True);
        let cnf = self.to_cnf(conds, false, false)?;
        let w = |n: &str| u::wild(self, n, std::slice::from_ref(s));
        let (p, q, w1, w2, w3, w4, w5) = (
            w("p")?,
            w("q")?,
            w("w1")?,
            w("w2")?,
            w("w3")?,
            w("w4")?,
            w("w5")?,
        );
        let f1 = |f: Func, x: Expr| self.func(f, &[x]);
        let abs = |x: Expr| f1(Func::Abs, x);
        let parg = |x: Expr, y: Expr| self.func(Func::PeriodicArgument, &[x, y]);
        let rel = |k: Compound, x: Expr, y: Expr| self.relational(k, &x, &y);
        let lt_k = Compound::StrictLessThan;
        let le_k = Compound::LessThan;
        let sw3 = s + &w3;
        let pat_arg = &p * abs(f1(Func::Arg, &sw3 * &q)?)?;
        let pat_pa = abs(parg(sw3.pow(&p) * &q, w1.clone())?)?;
        let pat_ppa = abs(parg(
            f1(Func::PolarLift, sw3.clone())?.pow(&p) * &q,
            w1.clone(),
        )?)?;
        let patterns = [
            rel(lt_k, pat_arg.clone(), w2.clone())?,
            rel(le_k, pat_arg, w2.clone())?,
            rel(lt_k, pat_pa.clone(), w2.clone())?,
            rel(le_k, pat_pa, w2.clone())?,
            rel(lt_k, pat_ppa.clone(), w2.clone())?,
            rel(le_k, pat_ppa, w2.clone())?,
        ];
        let zero = self.zero();
        let sw3_abs = abs(s.pow(&w3))?.pow(&w4);
        let cos = |x: Expr| f1(Func::Cos, x);
        let cpat1 = rel(
            lt_k,
            &p - cos(&w1 * abs(f1(Func::Arg, s * &w5)?)? * &w2)? * &sw3_abs,
            zero.clone(),
        )?;
        let cpat2 = rel(
            lt_k,
            cos(&p - abs(parg(s.pow(&w1) * &w5, q.clone())?)? * &w2)? * &sw3_abs,
            zero.clone(),
        )?;
        let cpat3 = rel(
            lt_k,
            &p - cos(abs(parg(
                f1(Func::PolarLift, s.clone())?.pow(&w1) * &w5,
                q.clone(),
            )?)? * &w2)?
                * &sw3_abs,
            zero.clone(),
        )?;
        let re_s = f1(Func::Re, s.clone())?;
        let pi2 = self.special(Special::Pi) / 2;
        for c in make_args(&cnf, Compound::And) {
            let mut a_ = oo.clone();
            let mut aux_ = vec![];
            for d in make_args(&c, Compound::Or) {
                let mut d = d;
                if is_relational(&d) && self.free_symbols(&d.args()[1]).contains(s) {
                    d = self.rel_reversed(&d).expect("relational");
                }
                if matches!(
                    d.node(),
                    Node::Compound(Compound::GreaterThan | Compound::StrictGreaterThan, _)
                ) {
                    d = self.rel_reversedsign(&d).expect("relational");
                }
                let mut m = None;
                for pat in &patterns {
                    m = super::prog::mtch(self, &d, pat)?;
                    if m.is_some() {
                        break;
                    }
                }
                if let Some(m) = &m {
                    let mq = super::prog::g(m, &q);
                    if ask(&mq, Fact::Positive) == Some(true)
                        && self.div_(&super::prog::g(m, &w2), &super::prog::g(m, &p)) == pi2
                    {
                        let mw3 = super::prog::g(m, &w3);
                        let r = f1(Func::Re, s + &mw3)?;
                        d = self.relational(Compound::StrictLessThan, &self.neg_(&r), &zero)?;
                    }
                }
                let mut m = super::prog::mtch(self, &d, &cpat1)?;
                if m.is_none() {
                    m = super::prog::mtch(self, &d, &cpat2)?;
                }
                if m.is_none() {
                    m = super::prog::mtch(self, &d, &cpat3)?;
                }
                if let Some(m) = &m
                    && [&w1, &w2, &w3, &w4, &w5]
                        .iter()
                        .all(|w| ask(&super::prog::g(m, w), Fact::Positive) == Some(true))
                {
                    d = self.relational(
                        Compound::StrictGreaterThan,
                        &re_s,
                        &super::prog::g(m, &p),
                    )?;
                }
                let replaced = self.replace_walk(&d, false, &mut |n: &Expr| {
                    Ok(match n.node() {
                        Node::Func(Func::Re, v) => {
                            Some(self.as_real_imag_pub(&self.expand(&v[0])?)?.0)
                        }
                        _ => None,
                    })
                })?;
                let d_ = self.subs(&replaced, &re_s, t)?;
                let eq_ne = matches!(
                    d.node(),
                    Node::Compound(Compound::Equality | Compound::Unequality, _)
                );
                if !is_relational(&d) || eq_ne || u::has(&d_, s) || !u::has(&d_, t) {
                    aux_.push(d);
                    continue;
                }
                let soln = self.solve_inequality_(&d_, t, false)?;
                let soln_eq_ne = matches!(
                    soln.node(),
                    Node::Compound(Compound::Equality | Compound::Unequality, _)
                );
                if !is_relational(&soln) || soln_eq_ne {
                    aux_.push(d);
                    continue;
                }
                let (lts, _) = lts_gts(&soln);
                if lts == *t {
                    return Ok(None);
                }
                a_ = self.func(Func::Min, &[lts, a_])?;
            }
            if a_ != oo {
                a = self.func(Func::Max, &[a_, a])?;
            } else {
                aux = self.and_or(true, vec![aux, self.and_or(false, aux_)?])?;
            }
        }
        let aux = if is_relational(&aux) {
            self.rel_canonical(&aux)?
        } else {
            aux
        };
        Ok(Some((a, aux)))
    }
    fn is_contradictory(&self, cond: &Expr) -> bool {
        // Each `x < y` as `(y - x, true)`, and `x <= y` as `(y - x, false)`.
        let mut signs: Vec<(Expr, bool)> = vec![];
        for c in make_args(cond, Compound::And) {
            let Node::Compound(k, v) = c.node() else {
                continue;
            };
            if *k == Compound::Equality {
                let angle = match (v[0].node(), &v[1]) {
                    (Node::Func(Func::Abs, x), y) => (&x[0], y),
                    _ => (&v[0], &v[1]),
                };
                if let Node::Func(Func::Arg, x) = angle.0.node()
                    && ask(&x[0], Fact::ExtendedReal) == Some(true)
                    && ask(angle.1, Fact::Nonzero) == Some(true)
                    && *angle.1 != self.special(Special::Pi)
                {
                    return true;
                }
                continue;
            }
            let strict = matches!(k, Compound::StrictLessThan | Compound::StrictGreaterThan);
            if !strict && !matches!(k, Compound::LessThan | Compound::GreaterThan) {
                continue;
            }
            let (low, high) = lts_gts(&c);
            let sign = self.sub_(&high, &low);
            let opposite = self.neg_(&sign);
            if signs
                .iter()
                .any(|(x, other)| *x == opposite && (strict || *other))
            {
                return true;
            }
            signs.push((sign, strict));
        }
        false
    }
    fn laplace_replie(&self, x: &Expr, y: &Expr, s: &Expr, a: &Expr) -> Result<Expr> {
        let pos = |e: &Expr| ask(e, Fact::Positive) == Some(true) || is_abs(e);
        if !pos(x) || !pos(y) {
            return self.relational(Compound::StrictLessThan, x, y);
        }
        if let Some(r) = self.laplace_bigger(x, y, s, a)? {
            return Ok(self.boolean(!r));
        }
        self.relational(Compound::StrictLessThan, x, y)
    }
    fn laplace_bigger(&self, ex1: &Expr, ex2: &Expr, s: &Expr, a: &Expr) -> Result<Option<bool>> {
        if u::has(ex1, s) && u::has(ex2, s) {
            return Ok(None);
        }
        let ex1 = if is_abs(ex1) {
            ex1.args()[0].clone()
        } else {
            ex1.clone()
        };
        let ex2 = if is_abs(ex2) {
            ex2.args()[0].clone()
        } else {
            ex2.clone()
        };
        if u::has(&ex1, s) {
            let inv = |e: &Expr| self.pow_(e, &self.int(-1));
            return self.laplace_bigger(&inv(&ex2), &inv(&ex1), s, a);
        }
        // power(ex2)
        let n = if ex2 == *s {
            self.one()
        } else {
            match ex2.node() {
                Node::Pow([b, e]) if b == s => e.clone(),
                _ => return Ok(None),
            }
        };
        let abs = |e: &Expr| self.func(Func::Abs, std::slice::from_ref(e));
        let truth = |r: Result<Expr>| -> Result<Option<bool>> {
            match r {
                Ok(e) if u::is_true(&e) => Ok(Some(true)),
                Ok(e) if u::is_false(&e) => Ok(Some(false)),
                Ok(e) => Err(Error::RelationalTruth(e)),
                Err(e) => Err(e),
            }
        };
        let body = || -> Result<Option<bool>> {
            let abs_ex1 = abs(&ex1)?;
            let an = self.pow_(&abs(a)?, &n);
            if truth(self.relational(Compound::StrictGreaterThan, &n, &self.zero()))? == Some(true)
                && u::is_true(&self.relational(Compound::LessThan, &abs_ex1, &an)?)
            {
                return Ok(Some(false));
            }
            if truth(self.relational(Compound::StrictLessThan, &n, &self.zero()))? == Some(true)
                && u::is_true(&self.relational(Compound::GreaterThan, &abs_ex1, &an)?)
            {
                return Ok(Some(true));
            }
            Ok(None)
        };
        match body() {
            Err(Error::Type(_) | Error::RelationalTruth(_)) => Ok(None),
            r => r,
        }
    }
}
