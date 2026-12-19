//! Substitution: `manual_diff`, `manual_subs`, `find_substitutions` (the
//! method of SIN, from "Symbolic Integration: The Stormy Decade") and
//! `substitution_rule`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Expr, Func, Node};
use crate::number::Integer;

use super::rules::{Kind, Rule};
use super::steps::Step;
use super::util::{
    IsInteger, args, find, func_of, int_value, is_func, is_hyperbolic, is_inverse_trig, is_trig,
    mget,
};

/// A substitution `(u, constant, new_integrand)`.
pub type Substitution = (Expr, Expr, Expr);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ManualSubstitutionContext {
    /// `manual_diff(f, symbol)`: the derivative in the form
    /// `find_substitutions` expects (`sec(x)**2` for `tan(x)`, ...).
    fn manual_diff(&self, f: &Expr, x: &Expr) -> Result<Expr>;
    /// `manual_subs(expr, [(old, new), ...])`: `subs`, where an `old` that
    /// is `log(x0)` also replaces the powers of `x0` by `exp`.
    fn manual_subs(&self, expr: &Expr, seq: &[(Expr, Expr)]) -> Result<Expr>;
    /// `find_substitutions(integrand, symbol, u_var)`.
    fn find_substitutions(
        &self,
        integrand: &Expr,
        x: &Expr,
        u_var: &Expr,
    ) -> Result<Vec<Substitution>>;
}

impl ManualSubstitutionContext for crate::Context {
    fn manual_diff(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        let a = args(f);
        if let Some(arg) = a.first() {
            let d = || self.mdiff(arg, x);
            let p2 = |e: Expr| self.pow_(&e, &self.int(2));
            match f.node() {
                Node::Func(Func::Tan, _) => {
                    return Ok(self.mul_(vec![d()?, p2(self.mf(Func::Sec, arg))]));
                }
                Node::Func(Func::Cot, _) => {
                    return Ok(self.neg_(&self.mul_(vec![d()?, p2(self.mf(Func::Csc, arg))])));
                }
                Node::Func(Func::Sec, _) => {
                    return Ok(self.mul_(vec![
                        d()?,
                        self.mf(Func::Sec, arg),
                        self.mf(Func::Tan, arg),
                    ]));
                }
                Node::Func(Func::Csc, _) => {
                    return Ok(self.neg_(&self.mul_(vec![
                        d()?,
                        self.mf(Func::Csc, arg),
                        self.mf(Func::Cot, arg),
                    ])));
                }
                Node::Add(_) => {
                    let mut terms = vec![];
                    for t in &a {
                        terms.push(self.manual_diff(t, x)?);
                    }
                    return Ok(self.add_(terms));
                }
                // `isinstance(f.args[0], Number)`: oo, -oo and nan too, but
                // not zoo (an AtomicExpr; `(zoo*k).diff(x)` is 0).
                Node::Mul(_)
                    if a.len() == 2
                        && (a[0].as_number().is_some()
                            || matches!(
                                a[0].node(),
                                Node::Special(
                                    crate::expr::Special::Infinity
                                        | crate::expr::Special::NegativeInfinity
                                        | crate::expr::Special::NaN
                                )
                            )) =>
                {
                    return Ok(self.mul_(vec![a[0].clone(), self.manual_diff(&a[1], x)?]));
                }
                _ => {}
            }
        }
        self.mdiff(f, x)
    }
    fn manual_subs(&self, expr: &Expr, seq: &[(Expr, Expr)]) -> Result<Expr> {
        let mut expr = expr.clone();
        let mut all: Vec<(Expr, Expr)> = seq.to_vec();
        for (old, new) in seq {
            if is_func(old, Func::Log) {
                // If log(x) = y, then exp(a*log(x)) = exp(a*y), that is,
                // x**a = exp(a*y).
                let x0 = old.args()[0].clone();
                expr = self.replace_walk(&expr, true, &mut |e: &Expr| {
                    Ok(match e.node() {
                        Node::Pow([b, ex]) if *b == x0 => {
                            Some(self.mf(Func::Exp, &self.mul_(vec![ex.clone(), new.clone()])))
                        }
                        _ => None,
                    })
                })?;
                all.push((x0, self.mf(Func::Exp, new)));
            }
        }
        self.msubs_seq(&expr, &all)
    }
    fn find_substitutions(
        &self,
        integrand: &Expr,
        x: &Expr,
        u_var: &Expr,
    ) -> Result<Vec<Substitution>> {
        let mut results: Vec<Substitution> = vec![];
        let mut cands = self.possible_subterms(integrand, x)?;
        cands.extend(self.exp_subterms(integrand, x)?);
        let mut seen: Vec<Expr> = vec![];
        for u in cands {
            if seen.contains(&u) {
                continue;
            }
            seen.push(u.clone());
            if u == *x {
                continue;
            }
            let u_diff = self.manual_diff(&u, x)?;
            let Some((constant, new_integrand)) =
                self.test_subterm(integrand, x, u_var, &u, &u_diff)?
            else {
                continue;
            };
            if new_integrand == self.msubs(integrand, x, u_var)? {
                continue;
            }
            let substitution = (u, constant, new_integrand);
            if !results.contains(&substitution) {
                results.push(substitution);
            }
        }
        Ok(results)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualSubstitutionContextInternal {
    fn test_subterm(
        &self,
        integrand: &Expr,
        x: &Expr,
        u_var: &Expr,
        u: &Expr,
        u_diff: &Expr,
    ) -> Result<Option<(Expr, Expr)>>;
    /// The `exp` terms of `find_substitutions`: the nonlinear ones, and
    /// `exp(gcd*x)` for the `exp(n*x)` with integer `n`.
    fn exp_subterms(&self, term: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `possible_subterms(term)`.
    fn possible_subterms(&self, term: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `substitution_rule`.
    fn substitution_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
}

impl ManualSubstitutionContextInternal for crate::Context {
    fn test_subterm(
        &self,
        integrand: &Expr,
        x: &Expr,
        u_var: &Expr,
        u: &Expr,
        u_diff: &Expr,
    ) -> Result<Option<(Expr, Expr)>> {
        if u_diff.is_zero() {
            return Ok(None);
        }
        let substituted = self.div_(integrand, u_diff);
        let substituted = self.manual_subs(&substituted, &[(u.clone(), u_var.clone())])?;
        let substituted = self.mcancel(&substituted)?;
        if self.mfree(&substituted, x) {
            return Ok(None);
        }
        // avoid increasing the degree of a rational function
        if self.mis_ratfn(integrand, std::slice::from_ref(x))
            && self.mis_ratfn(&substituted, std::slice::from_ref(u_var))
        {
            let deg = |e: &Expr, v: &Expr| -> Result<Expr> {
                let (n, d) = self.as_numer_denom(e);
                let (a, b) = (self.degree_in(&n, v)?, self.degree_in(&d, v)?);
                Ok(if self.mgt(&b, &a)? == self.strue() {
                    b
                } else {
                    a
                })
            };
            let before = deg(integrand, x)?;
            let after = deg(&substituted, u_var)?;
            if super::util::is_true(&self.mgt(&after, &before)?) {
                return Ok(None);
            }
        }
        Ok(Some(self.as_independent(
            &substituted,
            std::slice::from_ref(u_var),
            Some(false),
        )))
    }
    fn exp_subterms(&self, term: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let mut linear: Vec<Integer> = vec![];
        let mut terms = vec![];
        let n = self.mwild_p("n", &[], Arc::new(IsInteger))?;
        let pat = self.mul_(vec![n.clone(), x.clone()]);
        for e in find(term, |e| is_func(e, Func::Exp)) {
            let arg = &e.args()[0];
            if !self.mfs(arg, x) {
                continue;
            }
            match self.pattern_match(arg, &pat, false)? {
                Some(m) if !m.0.is_empty() => {
                    linear.push(int_value(&mget(&m, &n).unwrap()).unwrap());
                }
                _ => terms.push(e.clone()),
            }
        }
        if let Some((first, rest)) = linear.split_first() {
            let mut g = first.clone();
            for k in rest {
                g = g.gcd(k);
                if g.is_one() {
                    break;
                }
            }
            terms.push(self.mf(
                Func::Exp,
                &self.mul_(vec![
                    self.number(crate::number::Number::Integer(g)),
                    x.clone(),
                ]),
            ));
        }
        Ok(terms)
    }
    fn possible_subterms(&self, term: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let a = args(term);
        if is_trig(term)
            || is_hyperbolic(term)
            || is_inverse_trig(term)
            || matches!(func_of(term), Some(Func::Exp | Func::Log | Func::Heaviside))
        {
            return Ok(vec![a[0].clone()]);
        }
        match func_of(term) {
            Some(
                Func::ChebyshevT
                | Func::ChebyshevU
                | Func::Legendre
                | Func::Hermite
                | Func::Laguerre,
            ) => return Ok(vec![a[1].clone()]),
            Some(Func::Gegenbauer | Func::AssocLaguerre) => return Ok(vec![a[2].clone()]),
            Some(Func::Jacobi) => return Ok(vec![a[3].clone()]),
            _ => {}
        }
        match term.node() {
            Node::Mul(_) | Node::Add(_) => {
                let mut r = vec![];
                for u in a {
                    r.push(u.clone());
                    r.extend(self.possible_subterms(&u, x)?);
                }
                Ok(r)
            }
            Node::Pow([base, ex]) => {
                let mut r: Vec<Expr> = a
                    .iter()
                    .filter(|t| super::super::has(t, x))
                    .cloned()
                    .collect();
                if let Some(k) = int_value(ex) {
                    let abs = k.to_big().magnitude().clone();
                    for d in bela_ntheory::factor::primefactors(&k.to_big()) {
                        if d > 1.into() && d.magnitude() < &abs {
                            let d =
                                self.number(crate::number::Number::Integer(Integer::from_big(d)));
                            r.push(self.pow_(base, &d));
                        }
                    }
                    if let Node::Add(_) = base.node() {
                        for t in self.possible_subterms(base, x)? {
                            if let Node::Pow(_) = t.node() {
                                r.push(t);
                            }
                        }
                    }
                }
                Ok(r)
            }
            _ => Ok(vec![]),
        }
    }
    fn substitution_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let u_var = self.dummy(Some("u"), &[], None)?;
        let substitutions = self.find_substitutions(integrand, x, &u_var)?;
        let mut ways = vec![];
        for (u_func, c, substituted) in substitutions {
            let mut subrule = self.integral_steps(&substituted, &u_var)?;
            if subrule.contains_dont_know() {
                continue;
            }
            if !self.msimplify(&self.sub_(&c, &self.one()))?.is_zero() {
                let (_, denom) = self.as_numer_denom(&c);
                subrule = Rule::new(
                    &self.mul_(vec![c.clone(), substituted.clone()]),
                    &u_var,
                    Kind::ConstantTimes {
                        constant: c.clone(),
                        other: substituted.clone(),
                        substep: Box::new(subrule),
                    },
                );
                if !self.free_symbols(&denom).is_empty() {
                    let could_be_zero = match denom.node() {
                        Node::Mul(_) => args(&denom),
                        _ => vec![denom.clone()],
                    };
                    let mut piecewise = vec![];
                    for e in could_be_zero {
                        if ask(&e, Fact::Zero) != Some(false) {
                            let subbed =
                                self.manual_subs(integrand, &[(e.clone(), self.zero())])?;
                            let substep = self.integral_steps(&subbed, x)?;
                            piecewise.push((substep, self.meq(&e, &self.zero())?));
                        }
                    }
                    piecewise.push((subrule, self.strue()));
                    subrule = Rule::new(
                        &substituted,
                        x,
                        Kind::Piecewise {
                            subfunctions: piecewise,
                        },
                    );
                }
            }
            ways.push(Rule::new(
                integrand,
                x,
                Kind::U {
                    u_var: u_var.clone(),
                    u_func,
                    substep: Box::new(subrule),
                },
            ));
        }
        Ok(match ways.len() {
            0 => None,
            1 => ways.pop(),
            _ => Some(Rule::new(
                integrand,
                x,
                Kind::Alternative { alternatives: ways },
            )),
        })
    }
}
