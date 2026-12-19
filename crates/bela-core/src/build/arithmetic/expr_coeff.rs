//! `Expr.coeff(x)` (commutative, `n=1`) and `Expr.extract_additively(c)`
//! (`sympy/core/expr.py`), used across the kernel (trigonometric angles,
//! `minpoly`, rewrites, sets) as well as by `fu`.

use super::num::Coeff;
use crate::expr::{Context, Expr, Node, Special};
use crate::order::sympy_args;

fn is_add(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_))
}

/// `isinstance(e, Number)`.
fn is_number_class(e: &Expr) -> bool {
    Coeff::of(e).is_some_and(|c| c.is_number_class())
}

/// `a*b`.
fn fm(c: &Context, a: &Expr, b: &Expr) -> Expr {
    c.mul_(vec![a.clone(), b.clone()])
}

/// `a + b`.
fn fa(c: &Context, a: &Expr, b: &Expr) -> Expr {
    c.add_(vec![a.clone(), b.clone()])
}

impl Context {
    /// `e.coeff(x)` (commutative, `n=1`).
    pub fn expr_coeff(&self, e: &Expr, x: &Expr) -> Expr {
        if x.is_zero() {
            return self.zero();
        }
        if x == e {
            return self.one();
        }
        if x.is_one() {
            let co2: Vec<Expr> = self
                .make_add_args(e)
                .into_iter()
                .filter(|a| self.as_coeff_mul(a).0.is_one())
                .collect();
            return self.add_(co2);
        }
        let cset = |a: &Expr| -> Vec<Expr> {
            let mut c = self.make_mul_args(a);
            if let Some(c0) = Coeff::of(&c[0]).filter(Coeff::is_number_class) {
                if c0.is_negative() && !c0.is_minus_one() {
                    c[0] = c0.neg().expr(self);
                    c.insert(0, self.int(-1));
                }
            }
            let mut out: Vec<Expr> = vec![];
            for x in c {
                if !out.contains(&x) {
                    out.push(x);
                }
            }
            out
        };
        let xargs = cset(x);
        let mut co2 = vec![];
        for a in self.make_add_args(e) {
            let margs = cset(&a);
            if xargs.len() > margs.len() {
                continue;
            }
            let resid: Vec<Expr> = margs
                .iter()
                .filter(|m| !xargs.contains(m))
                .cloned()
                .collect();
            if resid.len() + xargs.len() == margs.len() {
                co2.push(self.mul_(resid));
            }
        }
        self.add_(co2)
    }

    /// `e.extract_additively(c)`.
    pub fn extract_add(&self, e: &Expr, c: &Expr) -> Option<Expr> {
        let is_num = |x: &Expr| is_number_class(x);
        if matches!(e.node(), Node::Special(Special::NaN)) {
            return None;
        }
        if c.is_zero() {
            return Some(e.clone());
        }
        if c == e {
            return Some(self.zero());
        }
        if e.is_zero() {
            return None;
        }
        if is_num(e)
            || is_num(c)
            || matches!(
                c.node(),
                Node::Special(Special::ComplexInfinity | Special::NaN)
            )
        {
            return self.extract_additively(e, c);
        }
        let or0 = |x: Option<Expr>| x.unwrap_or_else(|| self.zero());
        let none_if0 = |x: Expr| (!x.is_zero()).then_some(x);
        if is_add(c) && is_num(&sympy_args(c)[0]) {
            let co = self.expr_coeff(e, c);
            let xa0 = fm(self, &or0(self.extract_add(&co, &self.one())), c);
            if !xa0.is_zero() {
                let diff = self.sub_(e, &fm(self, &co, c));
                let d2 = self
                    .extract_add(&diff, c)
                    .filter(|x| !x.is_zero())
                    .unwrap_or(diff);
                return none_if0(fa(self, &xa0, &d2));
            }
            let (h, t) = self.as_coeff_add(c);
            let (sh, st) = self.as_coeff_add(e);
            let xa = self.extract_add(&sh.expr(self), &h.expr(self))?;
            let xa2 = self.extract_add(&st, &t)?;
            return Some(fa(self, &xa, &xa2));
        }
        // _corem
        let mut co = vec![];
        let mut non = vec![];
        for i in self.make_add_args(e) {
            let ci = self.expr_coeff(&i, c);
            if ci.is_zero() {
                non.push(i);
            } else {
                co.push(ci);
            }
        }
        let (co, diff) = (self.add_(co), self.add_(non));
        let xa0 = fm(self, &or0(self.extract_add(&co, &self.one())), c);
        if !xa0.is_zero() {
            let d2 = self
                .extract_add(&diff, c)
                .filter(|x| !x.is_zero())
                .unwrap_or(diff);
            return none_if0(fa(self, &xa0, &d2));
        }
        let mut coeffs = vec![];
        let mut rest = e.clone();
        for a in self.make_add_args(c) {
            let (ac, at) = self.as_coeff_mul(&a);
            let co = self.expr_coeff(&rest, &at);
            if co.is_zero() {
                return None;
            }
            let (coc, cot) = self.as_coeff_add(&co);
            let xa = self.extract_add(&coc.expr(self), &ac.expr(self))?;
            rest = self.sub_(&rest, &fm(self, &co, &at));
            coeffs.push(fm(self, &fa(self, &cot, &xa), &at));
        }
        coeffs.push(rest);
        Some(self.add_(coeffs))
    }
}
