//! The Mathieu functions `mathieus`, `mathieuc`, `mathieusprime` and
//! `mathieucprime` (`sympy/functions/special/mathieu_functions.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::expr::{Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MathieuContextInternal {
    /// `eval(a, q, z)` of a Mathieu function.
    fn eval_mathieu(&self, f: Func, a: &Expr, q: &Expr, z: &Expr) -> Option<Expr>;
    /// `fdiff(i + 1)` of a Mathieu function: only in `z`.
    fn mathieu_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Option<Expr>;
}

impl MathieuContextInternal for crate::Context {
    fn eval_mathieu(&self, f: Func, a: &Expr, q: &Expr, z: &Expr) -> Option<Expr> {
        if is_number_class(q) && q.is_zero() {
            // sqrt(a)*z
            let sa = self.sqrt1(a);
            let w = self.m2(&sa, z);
            return Some(match f {
                Func::Mathieus => self.sf1(Func::Sin, &w),
                Func::Mathieuc => self.sf1(Func::Cos, &w),
                Func::Mathieusprime => self.m2(&sa, &self.sf1(Func::Cos, &w)),
                _ => self.neg_(&self.m2(&sa, &self.sf1(Func::Sin, &w))),
            });
        }
        if self.could_extract_minus_sign(z) {
            // mathieus and mathieucprime are odd in z, the others even.
            let r = self.sfn(f, &[a.clone(), q.clone(), self.neg_(z)]);
            return Some(match f {
                Func::Mathieus | Func::Mathieucprime => self.neg_(&r),
                _ => r,
            });
        }
        None
    }
    fn mathieu_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Option<Expr> {
        if i != 2 {
            return None;
        }
        let (a, q, z) = (&args[0], &args[1], &args[2]);
        let g = |g: Func| self.sfn(g, args);
        Some(match f {
            Func::Mathieus => g(Func::Mathieusprime),
            Func::Mathieuc => g(Func::Mathieucprime),
            _ => {
                // (2*q*cos(2*z) - a)*mathieus(a, q, z) (mathieuc for mathieucprime)
                let c = self.sf1(Func::Cos, &self.m2(&self.int(2), z));
                let k = self.sub_(&self.mul_(vec![self.int(2), q.clone(), c]), a);
                let base = if f == Func::Mathieusprime {
                    Func::Mathieus
                } else {
                    Func::Mathieuc
                };
                self.m2(&k, &g(base))
            }
        })
    }
}
