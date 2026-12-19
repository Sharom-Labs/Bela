//! SymPy's `Factors` and `Term` (`sympy/core/exprtools.py`): a product as
//! a dict `{base: exponent}`, and a term as `coeff*numer/denom`, with
//! their arithmetic (`mul`, `div`, `normal`, `gcd`, `lcm`, `pow`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use std::cmp::Ordering;

use super::num::Coeff;
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::number::{Integer, Number};

/// SymPy's `Factors`: `{base: exponent}`, in insertion order (a dict).
#[derive(Clone, Debug, Default)]
pub struct Factors(pub Vec<(Expr, Expr)>);

impl PartialEq for Factors {
    /// Dict equality: the same bases with equal exponents.
    fn eq(&self, other: &Factors) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .all(|(k, v)| other.get(k).is_some_and(|w| w == v))
    }
}

impl Factors {
    /// The exponent of `b`.
    pub fn get(&self, b: &Expr) -> Option<&Expr> {
        self.0.iter().find(|(k, _)| k == b).map(|(_, e)| e)
    }

    fn set(&mut self, b: Expr, e: Expr) {
        match self.0.iter_mut().find(|(k, _)| *k == b) {
            Some(slot) => slot.1 = e,
            None => self.0.push((b, e)),
        }
    }

    fn remove(&mut self, b: &Expr) {
        self.0.retain(|(k, _)| k != b);
    }

    /// `is_one`: no factors.
    pub fn is_one(&self) -> bool {
        self.0.is_empty()
    }

    /// `is_zero`: the only base is `0`.
    pub fn is_zero(&self) -> bool {
        self.0.len() == 1
            && self.0[0].0.is_zero()
            && self.0[0].0.as_number().is_some_and(Number::is_exact)
    }
}

/// Equal to 1 by value (`n == 1`, a Float too).
fn eq_one(n: &Number) -> bool {
    match n {
        Number::Float(f) => f.value() == 1.0,
        n => n.is_one(),
    }
}

/// Equal to -1 by value.
fn eq_minus_one(n: &Number) -> bool {
    match n {
        Number::Float(f) => f.value() == -1.0,
        n => n.is_minus_one(),
    }
}

/// `_isnumber(e)`: a number (as SymPy's `is_Number`).
fn number(e: &Expr) -> Option<Coeff> {
    Coeff::of(e).filter(Coeff::is_number_class)
}

/// The sign of a number: `d <= 0`, `d >= 0` as SymPy compares it (NaN
/// is neither).
fn sign(c: &Coeff) -> Option<Ordering> {
    if c.is_zero() {
        Some(Ordering::Equal)
    } else if c.is_positive() {
        Some(Ordering::Greater)
    } else if c.is_negative() {
        Some(Ordering::Less)
    } else {
        None
    }
}

impl Context {
    /// `Factors(expr)`.
    pub fn factors_of(&self, e: &Expr) -> Result<Factors> {
        let mut f = Factors::default();
        // SymPy Float(1) is not equal to S.One, even when created
        // by sympifying a plain Python literal.
        if e.is_one() && e.as_number().is_some_and(Number::is_exact) {
            return Ok(f);
        }
        if e.is_zero() && e.as_number().is_some_and(Number::is_exact) {
            f.set(self.zero(), self.one());
            return Ok(f);
        }
        if number(e).is_some() {
            let mut n = e.clone();
            let negative = self.relational(Compound::StrictLessThan, e, &self.zero())?;
            if matches!(negative.node(), Node::Special(Special::True)) {
                f.set(self.int(-1), self.one());
                n = self.neg_(&n);
            }
            if !(n.is_one() && n.as_number().is_some_and(Number::is_exact)) {
                match n.as_number() {
                    Some(Number::Rational(r)) => {
                        if !r.numer().is_one() {
                            f.set(self.number(Number::Integer(r.numer().clone())), self.one());
                        }
                        f.set(
                            self.number(Number::Integer(r.denom().clone())),
                            self.int(-1),
                        );
                    }
                    _ => f.set(n, self.one()),
                }
            }
            return Ok(f);
        }
        if e.args().is_empty() {
            f.set(e.clone(), self.one());
            return Ok(f);
        }
        // `c, nc = expr.args_cnc()`; the `I`s counted apart
        let args = self.make_mul_args(e);
        let (mut c, nc): (Vec<Expr>, Vec<Expr>) =
            args.into_iter().partition(crate::assume::commutes);
        let i = c
            .iter()
            .filter(|a| matches!(a.node(), Node::Special(Special::ImaginaryUnit)))
            .count();
        c.retain(|a| !matches!(a.node(), Node::Special(Special::ImaginaryUnit)));
        // `args_cnc()` splits a negative leading number into -1 and its
        // absolute value.
        if let Some(pos) = c.iter().position(|a| a.as_number().is_some()) {
            let n = c[pos].as_number().unwrap();
            if n.is_negative() && !n.is_minus_one() {
                let a = self.number(n.neg());
                c[pos] = self.int(-1);
                c.insert(pos + 1, a);
            }
        }
        // `Mul._from_args(c).as_powers_dict()`
        for t in &c {
            let (b, x) = self.as_base_exp(t);
            let cur = f.get(&b).cloned().unwrap_or_else(|| self.zero());
            f.set(b, self.add_(vec![cur, x]));
        }
        let keys: Vec<Expr> = f.0.iter().map(|(k, _)| k.clone()).collect();
        for k in keys {
            if let Some(Number::Rational(r)) = k.as_number() {
                let ex = f.get(&k).unwrap().clone();
                let p = self.number(Number::Integer(r.numer().clone()));
                let q = self.number(Number::Integer(r.denom().clone()));
                let fp = f.get(&p).cloned().unwrap_or_else(|| self.zero());
                f.set(p, self.add_(vec![fp, ex.clone()]));
                let fq = f.get(&q).cloned().unwrap_or_else(|| self.zero());
                f.set(q, self.sub_(&fq, &ex));
                f.remove(&k);
            }
        }
        if i > 0 {
            let iu = self.special(Special::ImaginaryUnit);
            let cur = f.get(&iu).cloned().unwrap_or_else(|| self.zero());
            f.set(iu, self.add_(vec![cur, self.int(i as i64)]));
        }
        if !nc.is_empty() {
            f.set(
                self.mul_unevaluated(nc).unwrap_or_else(|_| self.one()),
                self.one(),
            );
        }
        Ok(f)
    }

    /// `factors in (None, S.One)` of `Factors(dict)`: `S.One == dict`
    /// sympifies the dict to a `Dict`, whose `ordered` items compare their
    /// numbers, so a NaN against another number raises TypeError.
    fn dict_compared_to_one(&self, f: &Factors) -> Result<()> {
        if f.0.len() < 2 {
            return Ok(());
        }
        let pending = super::deferred_error_pending();
        let mut items: Vec<Expr> =
            f.0.iter()
                .map(|(k, v)| self.tuple_(vec![k.clone(), v.clone()]))
                .collect();
        crate::order::ordered(&mut items);
        match (!pending).then(super::take_deferred_error).flatten() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// `Factors(dict)`: the powers of `-1`, `1` and `I` with numeric
    /// exponents made canonical.
    pub fn factors_from_dict(&self, mut f: Factors) -> Result<Factors> {
        self.dict_compared_to_one(&f)?;
        let handle: Vec<Expr> =
            f.0.iter()
                .map(|(k, _)| k.clone())
                .filter(|k| {
                    matches!(k.node(), Node::Special(Special::ImaginaryUnit))
                    // `k in (-1, 1)`: by value, a Float too
                    || k.as_number().is_some_and(|n| eq_one(n) || eq_minus_one(n))
                })
                .collect();
        if handle.is_empty() {
            return Ok(f);
        }
        let mut i1 = self.one();
        for k in handle {
            let ex = f.get(&k).unwrap().clone();
            if number(&ex).is_none() {
                continue;
            }
            f.remove(&k);
            i1 = self.mul_(vec![i1, self.pow_(&k, &ex)]);
        }
        if i1.is_one() && i1.as_number().is_some_and(Number::is_exact) {
            return Ok(f);
        }
        for a in self.make_mul_args(&i1) {
            let exact_m1 = a
                .as_number()
                .is_some_and(|n| n.is_minus_one() && n.is_exact());
            if exact_m1 || matches!(a.node(), Node::Special(Special::ImaginaryUnit)) {
                f.set(a, self.one());
            } else if let Node::Pow([b, x]) = a.node() {
                let cur = f.get(b).cloned().unwrap_or_else(|| self.zero());
                f.set(b.clone(), self.add_(vec![cur, x.clone()]));
            } else if a.as_number().is_some_and(eq_one) {
                f.set(a, self.one());
            } else if a.as_number().is_some_and(eq_minus_one) {
                f.set(self.neg_(&a), self.one());
                f.set(self.int(-1), self.one());
            } else {
                return Err(Error::InvalidArgument(format!(
                    "unexpected factor in i1: {a}"
                )));
            }
        }
        Ok(f)
    }

    /// `Factors.as_expr()`.
    pub fn factors_as_expr(&self, f: &Factors) -> Expr {
        let args =
            f.0.iter()
                .map(|(b, x)| {
                    if x.is_one() && x.as_number().is_some_and(Number::is_exact) {
                        b.clone()
                    } else if let Some(Number::Integer(_)) = x.as_number() {
                        let (bb, be) = self.as_base_exp(b);
                        self.pow_(&bb, &self.keep_coeff(x, &be))
                    } else {
                        self.pow_(b, x)
                    }
                })
                .collect();
        self.mul_(args)
    }

    /// `Factors.mul(other)`.
    pub fn factors_mul(&self, s: &Factors, other: &Factors) -> Result<Factors> {
        if s.is_zero() || other.is_zero() {
            return self.factors_of(&self.zero());
        }
        let mut f = s.clone();
        for (factor, ex) in &other.0 {
            if let Some(cur) = f.get(factor).cloned() {
                let e = self.add_(vec![cur, ex.clone()]);
                if e.is_zero() {
                    f.remove(factor);
                    continue;
                }
                f.set(factor.clone(), e);
            } else {
                f.set(factor.clone(), ex.clone());
            }
        }
        self.factors_from_dict(f)
    }

    /// `Factors.normal(other)`: both with their gcd removed (`other` given
    /// as an expression is checked for zero first, see `normal_expr`).
    pub fn factors_normal(&self, s: &Factors, other: &Factors) -> Result<(Factors, Factors)> {
        let mut sf = s.clone();
        let mut of = other.clone();
        for (factor, self_exp) in &s.0 {
            let Some(other_exp) = other.get(factor).cloned() else {
                continue;
            };
            let ex = self.sub_(self_exp, &other_exp);
            if ex.is_zero() {
                sf.remove(factor);
                of.remove(factor);
            } else if number(&ex).is_some() {
                // `exp > 0`, which raises for nan and zoo.
                let gt = self.relational(crate::Compound::StrictGreaterThan, &ex, &self.zero())?;
                if gt == self.boolean(true) {
                    sf.set(factor.clone(), ex);
                    of.remove(factor);
                } else {
                    sf.remove(factor);
                    of.set(factor.clone(), self.neg_(&ex));
                }
            } else if let Some(r) = self.extract_additively(self_exp, &other_exp) {
                if r.is_zero() {
                    sf.remove(factor);
                    of.remove(factor);
                } else {
                    sf.set(factor.clone(), r);
                    of.remove(factor);
                }
            } else {
                let mut other_exp = other_exp;
                let (sc, sa) = self.as_coeff_add(self_exp);
                if !sc.is_zero() {
                    let (oc, oa) = self.as_coeff_add(&other_exp);
                    let diff = sc.add(&oc.neg());
                    let cur = sf.get(factor).cloned().unwrap();
                    if diff.is_positive() {
                        sf.set(factor.clone(), self.sub_(&cur, &oc.expr(self)));
                        other_exp = oa;
                    } else if diff.is_negative() {
                        sf.set(factor.clone(), self.sub_(&cur, &sc.expr(self)));
                        let ocur = of.get(factor).cloned().unwrap();
                        of.set(factor.clone(), self.sub_(&ocur, &sc.expr(self)));
                        other_exp = self.sub_(&oa, &diff.expr(self));
                    } else {
                        sf.set(factor.clone(), sa);
                        other_exp = oa;
                    }
                }
                if other_exp.is_zero() {
                    of.remove(factor);
                } else {
                    of.set(factor.clone(), other_exp);
                }
            }
        }
        Ok((self.factors_from_dict(sf)?, self.factors_from_dict(of)?))
    }

    /// `Factors.div(other)`: both with their gcd removed (a zero `other`
    /// given as an expression is a `ZeroDivisionError`, see the binding).
    pub fn factors_div(&self, s: &Factors, other: &Factors) -> Result<(Factors, Factors)> {
        let mut quo = s.clone();
        let mut rem = Factors::default();
        for (factor, ex) in &other.0 {
            let mut ex = ex.clone();
            if let Some(q) = quo.get(factor).cloned() {
                let d = self.sub_(&q, &ex);
                if let Some(dn) = number(&d) {
                    let sg = sign(&dn);
                    if matches!(sg, Some(Ordering::Less | Ordering::Equal)) {
                        quo.remove(factor);
                    }
                    if matches!(sg, Some(Ordering::Greater | Ordering::Equal)) {
                        if !dn.is_zero() {
                            quo.set(factor.clone(), d.clone());
                        }
                        continue;
                    }
                    ex = self.neg_(&d);
                } else {
                    match self.extract_additively(&q, &ex) {
                        Some(r) => {
                            if r.is_zero() {
                                quo.remove(factor);
                            } else {
                                quo.set(factor.clone(), r);
                            }
                        }
                        None => {
                            let mut other_exp = ex.clone();
                            let (sc, sa) = self.as_coeff_add(&q);
                            if !sc.is_zero() {
                                let (oc, oa) = self.as_coeff_add(&other_exp);
                                let diff = sc.add(&oc.neg());
                                if diff.is_positive() {
                                    quo.set(factor.clone(), self.sub_(&q, &oc.expr(self)));
                                    other_exp = oa;
                                } else if diff.is_negative() {
                                    quo.set(factor.clone(), self.sub_(&q, &sc.expr(self)));
                                    other_exp = self.sub_(&oa, &diff.expr(self));
                                } else {
                                    quo.set(factor.clone(), sa);
                                    other_exp = oa;
                                }
                            }
                            if !other_exp.is_zero() {
                                rem.set(factor.clone(), other_exp);
                            }
                        }
                    }
                    continue;
                }
            }
            rem.set(factor.clone(), ex);
        }
        Ok((self.factors_from_dict(quo)?, self.factors_from_dict(rem)?))
    }

    /// `Factors.pow(n)` for a non-negative integer `n`.
    pub fn factors_pow(&self, s: &Factors, n: &Integer) -> Result<Factors> {
        let mut f = Factors::default();
        if !n.is_zero() {
            let n = self.number(Number::Integer(n.clone()));
            for (factor, ex) in &s.0 {
                f.set(factor.clone(), self.mul_(vec![ex.clone(), n.clone()]));
            }
        }
        self.factors_from_dict(f)
    }

    /// `Factors.gcd(other)`: the common bases with the smaller exponent
    /// (where that is decided).
    pub fn factors_gcd(&self, s: &Factors, other: &Factors) -> Result<Factors> {
        let mut f = Factors::default();
        for (factor, ex) in &s.0 {
            if let Some(o) = other.get(factor) {
                match facts(&self.sub_(ex, o)).negative() {
                    Some(true) => f.set(factor.clone(), ex.clone()),
                    Some(false) => f.set(factor.clone(), o.clone()),
                    None => {}
                }
            }
        }
        self.factors_from_dict(f)
    }

    /// `Factors.lcm(other)`: all the bases with the larger exponent.
    pub fn factors_lcm(&self, s: &Factors, other: &Factors) -> Result<Factors> {
        let mut f = s.clone();
        for (factor, ex) in &other.0 {
            let e = match f.get(factor) {
                // `max(exp, factors[factor])`
                Some(cur) => {
                    let comparison = self.relational(Compound::StrictGreaterThan, cur, ex)?;
                    match comparison.node() {
                        Node::Special(Special::True) => cur.clone(),
                        Node::Special(Special::False) => ex.clone(),
                        _ => return Err(Error::RelationalTruth(comparison)),
                    }
                }
                None => ex.clone(),
            };
            f.set(factor.clone(), e);
        }
        self.factors_from_dict(f)
    }

    /// `Term(expr)`: `(coeff, numer, denom)` of a commutative term, its
    /// sums made primitive.
    pub fn term_parts(&self, e: &Expr) -> Result<(Expr, Factors, Factors)> {
        if !crate::assume::commutes(e) {
            return Err(Error::InvalidArgument(
                "commutative expression expected".into(),
            ));
        }
        let (c, rest) = self.as_coeff_mul(e);
        let mut coeff = c.expr(self);
        let mut numer = Factors::default();
        let mut denom = Factors::default();
        let bump = |f: &mut Factors, b: Expr, x: i64| {
            let cur = f.get(&b).cloned().unwrap_or_else(|| self.zero());
            f.set(b, self.add_(vec![cur, self.int(x)]));
        };
        let factors = if rest.is_one() {
            vec![]
        } else {
            self.make_mul_args(&rest)
        };
        for factor in factors {
            let (mut base, exp) = self.decompose_power(&factor);
            let exp = exp
                .to_i64()
                .ok_or_else(|| Error::Unsupported("a huge exponent".into()))?;
            if matches!(base.node(), Node::Add(_)) {
                let (cont, prim) = self.primitive(&base);
                coeff = self.mul_(vec![coeff, self.pow_(&self.number(cont), &self.int(exp))]);
                base = prim;
            }
            if exp > 0 {
                bump(&mut numer, base, exp);
            } else {
                bump(&mut denom, base, -exp);
            }
        }
        // `Factors(numer)`, `Factors(denom)`
        self.dict_compared_to_one(&numer)?;
        self.dict_compared_to_one(&denom)?;
        Ok((coeff, numer, denom))
    }
}

#[cfg(test)]
#[path = "factors/tests.rs"]
mod tests;
