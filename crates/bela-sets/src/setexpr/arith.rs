//! `_set_add`, `_set_sub` (`sympy/sets/handlers/add.py`), `_set_mul` and
//! `_set_div` (`sympy/sets/handlers/mul.py`): interval arithmetic.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::SetOp;
use crate::build::logic::is_expr;
use crate::error::Result;
use crate::expr::{Compound, Expr, Node, Special};
use crate::set_node::Iv;

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(x) if *x == s)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SetexprArithContextInternal {
    /// `Interval(start, end, left_open, right_open)`.
    fn ivl(&self, start: &Expr, end: &Expr, lo: bool, ro: bool) -> Result<Expr>;
    /// `FiniteSet({v})`: a `FiniteSet` holding the `FiniteSet` of `v`
    /// (SymPy sympifies the Python set).
    fn finite_set_of_set(&self, v: Expr) -> Result<Expr>;
    fn reals_interval(&self) -> Result<Expr>;
    /// `_set_add(x, y)`.
    fn set_add_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>>;
    /// `_set_sub(x, y)`.
    fn set_sub_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>>;
    /// `_set_mul(x, y)`.
    fn set_mul_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>>;
    /// Interval multiplication: the least and greatest of the products of
    /// the ends, each with whether it is open, by Python's `min` and `max`
    /// of `(value, open)` tuples.
    fn interval_mul(&self, x: &Iv, y: &Iv) -> Result<Expr>;
    /// `_set_div(x, y)`.
    fn set_div_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>>;
}

impl SetexprArithContextInternal for crate::Context {
    fn ivl(&self, start: &Expr, end: &Expr, lo: bool, ro: bool) -> Result<Expr> {
        self.interval_new(start, end, &self.boolean(lo), &self.boolean(ro))
    }
    fn finite_set_of_set(&self, v: Expr) -> Result<Expr> {
        let inner = self.finite_set(vec![v], true)?;
        self.finite_set(vec![inner], true)
    }
    fn reals_interval(&self) -> Result<Expr> {
        self.ivl(&self.neg_oo(), &self.oo(), false, false)
    }
    fn set_add_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
        if let Some(a) = self.iv(x) {
            if let Some(b) = self.iv(y) {
                let s = self.add([a.start.clone(), b.start.clone()])?;
                let e = self.add([a.end.clone(), b.end.clone()])?;
                return self.ivl(&s, &e, a.lo || b.lo, a.ro || b.ro).map(Some);
            }
            if is_special(y, Special::Infinity) {
                if is_special(&a.start, Special::NegativeInfinity) {
                    return self.reals_interval().map(Some);
                }
                return self.finite_set_of_set(self.oo()).map(Some);
            }
            if is_special(y, Special::NegativeInfinity) {
                if is_special(&a.end, Special::Infinity) {
                    return self.reals_interval().map(Some);
                }
                return self.finite_set_of_set(self.neg_oo()).map(Some);
            }
            return Ok(None);
        }
        if is_expr(x) && is_expr(y) {
            return self.add([x.clone(), y.clone()]).map(Some);
        }
        Ok(None)
    }
    fn set_sub_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
        if let Some(a) = self.iv(x) {
            if let Some(b) = self.iv(y) {
                let s = self.sub(&a.start, &b.end)?;
                let e = self.sub(&a.end, &b.start)?;
                return self.ivl(&s, &e, a.lo || b.ro, a.ro || b.lo).map(Some);
            }
            if is_special(y, Special::Infinity) || is_special(y, Special::NegativeInfinity) {
                if is_special(&a.start, Special::NegativeInfinity) {
                    return self.reals_interval().map(Some);
                }
                return self.finite_set(vec![self.neg_oo()], true).map(Some);
            }
            return Ok(None);
        }
        if is_expr(x) && is_expr(y) {
            return self.sub(x, y).map(Some);
        }
        Ok(None)
    }
    fn set_mul_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
        if let (Some(a), Some(b)) = (self.iv(x), self.iv(y)) {
            return self.interval_mul(&a, &b).map(Some);
        }
        if is_expr(x) && is_expr(y) {
            return self.mul([x.clone(), y.clone()]).map(Some);
        }
        Ok(None)
    }
    fn interval_mul(&self, x: &Iv, y: &Iv) -> Result<Expr> {
        let m = |a: &Expr, b: &Expr| self.mul([a.clone(), b.clone()]);
        let comvals = [
            (m(&x.start, &y.start)?, x.lo || y.lo),
            (m(&x.start, &y.end)?, x.lo || y.ro),
            (m(&x.end, &y.start)?, x.ro || y.lo),
            (m(&x.end, &y.end)?, x.ro || y.ro),
        ];
        // Python's tuple `<` and `>`: the values, or the flags of equal
        // values.
        let cmp = |k: Compound, a: &(Expr, bool), b: &(Expr, bool)| -> Result<bool> {
            if a.0 == b.0 {
                Ok(if k == Compound::StrictLessThan {
                    !a.1 & b.1
                } else {
                    a.1 & !b.1
                })
            } else {
                self.py_truth(k, &a.0, &b.0)
            }
        };
        let mut min = &comvals[0];
        for v in &comvals[1..] {
            if cmp(Compound::StrictLessThan, v, min)? {
                min = v;
            }
        }
        let mut max = &comvals[0];
        for v in &comvals[1..] {
            if cmp(Compound::StrictGreaterThan, v, max)? {
                max = v;
            }
        }
        self.ivl(&min.0, &max.0, min.1, max.1)
    }
    fn set_div_handler(&self, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
        if let (Some(_), Some(b)) = (self.iv(x), self.iv(y)) {
            let p = self.mul([b.start.clone(), b.end.clone()])?;
            if crate::assume::facts(&p).negative() == Some(true) {
                return self.reals_interval().map(Some);
            }
            let s2 = if b.start.is_zero() {
                self.oo()
            } else {
                self.div(&self.one(), &b.start)?
            };
            let s1 = if b.end.is_zero() {
                self.neg_oo()
            } else {
                self.div(&self.one(), &b.end)?
            };
            let inv = self.ivl(&s1, &s2, b.ro, b.lo)?;
            return self.set_operation(SetOp::Mul, x, &inv).map(Some);
        }
        if is_expr(x) && is_expr(y) {
            return self.div(x, y).map(Some);
        }
        Ok(None)
    }
}
