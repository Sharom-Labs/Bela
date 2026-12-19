//! `_eval_is_eq` for `CRootOf`: a number equals the root when it is a
//! root of the polynomial lying in the root's isolating interval.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Interval, is_rootof, rootof_gen};
use crate::assume::{facts, fuzzy_and, is_number};
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootofEqContextInternal {
    /// `_eval_is_eq(lhs, rhs)` when either side is a `CRootOf`; `None`
    /// when no rule applies or the answer is unknown.
    fn crootof_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Option<Option<bool>>;
    fn crootof_eq_number(&self, r: &Expr, rhs: &Expr) -> Option<bool>;
}

impl RootofEqContextInternal for crate::Context {
    fn crootof_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Option<Option<bool>> {
        if is_rootof(lhs) && is_rootof(rhs) {
            return Some(Some(lhs == rhs || crate::pure_eq(lhs, rhs)));
        }
        let (r, other) = if is_rootof(lhs) {
            (lhs, rhs)
        } else if is_rootof(rhs) {
            (rhs, lhs)
        } else {
            return None;
        };
        Some(self.crootof_eq_number(r, other))
    }
    fn crootof_eq_number(&self, r: &Expr, rhs: &Expr) -> Option<bool> {
        if !is_number(rhs) {
            return None;
        }
        let f = facts(rhs);
        if f.finite() != Some(true) {
            return if f.finite() == Some(false) {
                Some(false)
            } else {
                None
            };
        }
        let expr = &r.args()[0];
        let g = rootof_gen(expr)?;
        let z = facts(&self.subs_(expr, &g, rhs).ok()?).zero();
        if z == Some(false) {
            return Some(false);
        }
        let o = (f.real(), f.imaginary());
        let real = self.crootof_is_real(r).ok()?;
        let s = (
            Some(real),
            Some(!real && self.crootof_is_imaginary(r).ok()?),
        );
        if o != s && o.0.is_some() && o.1.is_some() {
            return Some(false);
        }
        let (re, im) = self.as_real_imag_pub(rhs).ok()?;
        match self.crootof_interval(r).ok()? {
            Interval::Real(i) => {
                if facts(&im).zero() == Some(false) {
                    return Some(false);
                }
                let (a, b) = (self.big_rational(&i.a()), self.big_rational(&i.b()));
                fuzzy_and([self.is_le(&a, rhs), self.is_le(rhs, &b)])
            }
            Interval::Complex(i) => {
                let q = |x| self.big_rational(&x);
                let (r1, r2, i1, i2) = (q(i.ax()), q(i.bx()), q(i.ay()), q(i.by()));
                fuzzy_and([
                    self.is_le(&r1, &re),
                    self.is_le(&re, &r2),
                    self.is_le(&i1, &im),
                    self.is_le(&im, &i2),
                ])
            }
        }
    }
}
