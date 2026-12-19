//! `_set_pow` (`sympy/sets/handlers/power.py`): powers in interval
//! arithmetic.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::SetOp;
use crate::assume::facts;
use crate::build::logic::is_expr;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::set_node::Iv;
use crate::set_node::is_set;
use crate::set_node::is_true;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SetexprPowerContextInternal {
    /// `_set_pow(x, y)`.
    fn set_pow_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>>;
    /// `_set_pow(Interval, Integer)`.
    fn interval_pow_int(&self, x: &Iv, exponent: &Expr) -> Result<Expr>;
    /// `_set_pow(Interval, Infinity)`.
    fn interval_pow_oo(&self, b: &Iv) -> Result<Expr>;
}

impl SetexprPowerContextInternal for crate::Context {
    fn set_pow_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
        if let Some(b) = self.iv(x) {
            match y.node() {
                Node::Number(n) if n.as_integer().is_some() => {
                    if y.is_zero() {
                        return self.finite_set(vec![self.one()], true).map(Some);
                    }
                    return self.interval_pow_int(&b, y).map(Some);
                }
                Node::Special(Special::Infinity) => return self.interval_pow_oo(&b).map(Some),
                Node::Special(Special::NegativeInfinity) => {
                    let inv = self.set_operation(SetOp::Div, &self.one(), x)?;
                    return self.set_pow_handler(&inv, &self.oo());
                }
                _ => {}
            }
        }
        if is_set(x) && is_set(y) {
            let (sx, sy) = (self.symbol("x"), self.symbol("y"));
            let body = self.pow(&sx, &sy)?;
            let lam = self.lambda_new(&self.tuple_(vec![sx, sy]), &body)?;
            return self
                .imageset_new(&lam, vec![x.clone(), y.clone()])
                .map(Some);
        }
        if is_expr(x) && is_expr(y) {
            return self.pow(x, y).map(Some);
        }
        Ok(None)
    }
    fn interval_pow_int(&self, x: &Iv, exponent: &Expr) -> Result<Expr> {
        let s1 = self.pow(&x.start, exponent)?;
        let s2 = self.pow(&x.end, exponent)?;
        let positive = self.py_truth(Compound::StrictGreaterThan, exponent, &self.zero())?;
        let rising = if positive {
            self.relational(Compound::StrictGreaterThan, &s2, &s1)?
        } else {
            let ns = self.neg(&x.start)?;
            self.relational(Compound::StrictGreaterThan, &x.end, &ns)?
        };
        let (left_open, right_open, sleft) = if is_true(&rising) {
            (x.lo, x.ro, s2.clone())
        } else {
            (x.ro, x.lo, s1.clone())
        };
        let min_max = || -> Result<Expr> {
            let lo = self.func(Func::Min, &[s1.clone(), s2.clone()])?;
            let hi = self.func(Func::Max, &[s1.clone(), s2.clone()])?;
            self.ivl(&lo, &hi, left_open, right_open)
        };
        if facts(&x.start).positive() == Some(true) || facts(&x.end).negative() == Some(true) {
            return min_max();
        }
        let f = facts(exponent);
        if f.odd() == Some(true) {
            if f.negative() == Some(true) {
                if x.start.is_zero() {
                    return self.ivl(&s2, &self.oo(), x.ro, false);
                }
                if x.end.is_zero() {
                    return self.ivl(&self.neg_oo(), &s1, true, x.lo);
                }
                let a = self.ivl(&self.neg_oo(), &s1, true, x.lo)?;
                let b = self.ivl(&s2, &self.oo(), x.ro, false)?;
                return self.set_union(vec![a, b], true);
            }
            return self.ivl(&s1, &s2, x.lo, x.ro);
        }
        // An integer exponent is even here.
        if f.negative() == Some(true) {
            if x.start.is_zero() {
                return self.ivl(&s2, &self.oo(), x.ro, false);
            }
            if x.end.is_zero() {
                return self.ivl(&s1, &self.oo(), x.lo, false);
            }
            return self.ivl(&self.zero(), &self.oo(), false, false);
        }
        let iv = self.ivl(&x.start, &x.end, x.lo, x.ro)?;
        let zero_out = !self.set_in(&iv, &self.zero())?;
        self.ivl(&self.zero(), &sleft, zero_out, left_open)
    }
    fn interval_pow_oo(&self, b: &Iv) -> Result<Expr> {
        let (one, m1) = (self.one(), self.int(-1));
        let fs = |v: Vec<Expr>| self.finite_set(v, true);
        let (lt, gt) = (Compound::StrictLessThan, Compound::StrictGreaterThan);
        if facts(&b.start).nonnegative() == Some(true) {
            if self.py_truth(lt, &b.end, &one)? {
                return fs(vec![self.zero()]);
            }
            if self.py_truth(gt, &b.start, &one)? {
                return fs(vec![self.oo()]);
            }
            return self.ivl(&self.zero(), &self.oo(), false, false);
        }
        if facts(&b.end).negative() == Some(true) {
            if self.py_truth(gt, &b.start, &m1)? {
                return fs(vec![self.zero()]);
            }
            if self.py_truth(lt, &b.end, &m1)? {
                return fs(vec![self.neg_oo(), self.oo()]);
            }
            return self.ivl(&self.neg_oo(), &self.oo(), false, false);
        }
        if self.py_truth(gt, &b.start, &m1)? {
            if self.py_truth(lt, &b.end, &one)? {
                return fs(vec![self.zero()]);
            }
            return self.ivl(&self.zero(), &self.oo(), false, false);
        }
        self.ivl(&self.neg_oo(), &self.oo(), false, false)
    }
}
