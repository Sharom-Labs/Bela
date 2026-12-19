//! SymPy's `ExpressionDomain` (`EX`) over a context: the expression
//! backend of `bela-polys`' `EX` elements.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Zero as _;
use bela_polys::domain::{Coef, Dom, PolyError};
use bela_polys::ex::{ExBackend, ExDomain, ExElem, ExObj};
use bela_polys::rings::SPoly;

use super::{coef_to_expr, dom_coef_to_expr, expr_to_coef};
use crate::display::to_str;
use crate::expr::{Context, Expr, Node};
use crate::number::{Integer, Number};

/// An `EX` element's expression.
#[derive(Debug)]
struct ExprObj(Expr);

impl ExObj for ExprObj {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn eq_dyn(&self, other: &dyn ExObj) -> bool {
        other
            .as_any()
            .downcast_ref::<ExprObj>()
            .is_some_and(|o| o.0 == self.0)
    }
    fn hash_dyn(&self) -> u64 {
        self.0.structural_hash()
    }
    fn is_zero(&self) -> bool {
        crate::assume::ask(&self.0, crate::assume::Fact::Zero) == Some(true)
    }
    fn sort_cmp(&self, other: &dyn ExObj) -> Ordering {
        let o = other
            .as_any()
            .downcast_ref::<ExprObj>()
            .expect("an EX element");
        crate::order::sort_key(&self.0).cmp(&crate::order::sort_key(&o.0))
    }
    fn alg_is_negative(&self, rep: &[BigRational]) -> Option<bool> {
        if !crate::build::compare::is_comparable(&self.0) {
            return None;
        }
        if rep.is_empty() {
            return Some(false);
        }
        let c = self.0.context();
        let n = rep.len();
        let terms = rep
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let k = c.int((n - 1 - i) as i64);
                c.mul_(vec![
                    coef_to_expr(&c, &Coef::Rat(q.clone())),
                    c.pow_(&self.0, &k),
                ])
            })
            .collect();
        let e = c.add_(terms);
        Some(c.is_lt(&e, &c.zero()) == Some(true))
    }
}

pub(crate) fn ex_elem(e: Expr) -> ExElem {
    ExElem(std::sync::Arc::new(ExprObj(e)))
}

pub(crate) fn ex_expr(e: &ExElem) -> Expr {
    e.0.as_any()
        .downcast_ref::<ExprObj>()
        .expect("an EX element")
        .0
        .clone()
}

/// `ExpressionDomain` over a context.
struct CoreEx(Context);

impl CoreEx {
    /// `Expression.simplify(ex)`: `ex.cancel().expand(mul=True, deep=False)`
    /// with the other hints off.
    fn simplify(&self, e: Expr) -> ExElem {
        let c = &self.0;
        let e = c.cancel(&e, &[]).unwrap_or(e);
        ex_elem(c.expand_mul_top(&e))
    }

    /// The elements' arithmetic is Python's operators on the expressions
    /// (`f.ex + g.ex`), dispatching to reflected higher-priority operands.
    /// A raised error is deferred to the public boundary (the domain's
    /// arithmetic is infallible here).
    fn op(&self, r: crate::Result<Expr>) -> Expr {
        r.unwrap_or_else(|error| {
            crate::build::defer_error(error);
            self.0.nan()
        })
    }

    fn is_zero_elem(&self, a: &ExElem) -> bool {
        ex_expr(a).is_zero()
    }
}

impl ExBackend for CoreEx {
    fn id(&self) -> usize {
        self.0.as_raw() as usize
    }
    fn int_elem(&self, n: &BigInt) -> ExElem {
        ex_elem(self.0.number(Number::Integer(Integer::from(n.clone()))))
    }
    fn rat_elem(&self, r: &BigRational) -> ExElem {
        ex_elem(coef_to_expr(&self.0, &Coef::Rat(r.clone())))
    }
    fn poly_elem(&self, p: &SPoly) -> ExElem {
        ex_elem(coef_to_expr(
            &self.0,
            &Coef::Poly(std::sync::Arc::new(p.clone())),
        ))
    }
    fn coef_elem(&self, a: &Coef, k0: &Dom) -> ExElem {
        ex_elem(dom_coef_to_expr(&self.0, a, k0))
    }
    fn raw_add(&self, a: &ExElem, b: &ExElem) -> ExElem {
        ex_elem(self.op(self.0.py_add(&ex_expr(a), &ex_expr(b))))
    }
    fn raw_sub(&self, a: &ExElem, b: &ExElem) -> ExElem {
        ex_elem(self.op(self.0.py_sub(&ex_expr(a), &ex_expr(b))))
    }
    fn raw_mul(&self, a: &ExElem, b: &ExElem) -> ExElem {
        ex_elem(self.op(self.0.py_mul(&ex_expr(a), &ex_expr(b))))
    }
    fn raw_div(&self, a: &ExElem, b: &ExElem) -> ExElem {
        ex_elem(self.op(self.0.py_div(&ex_expr(a), &ex_expr(b))))
    }
    fn raw_pow(&self, a: &ExElem, n: usize) -> ExElem {
        ex_elem(self.op(self.0.py_pow(&ex_expr(a), &self.0.int(n as i64))))
    }
    fn raw_lt(&self, a: &ExElem, b: &ExElem) -> bela_polys::domain::PResult<bool> {
        use crate::expr::{Compound, Special};
        let relation = self
            .0
            .relational(Compound::StrictLessThan, &ex_expr(a), &ex_expr(b))
            .map_err(|error| match error {
                crate::Error::Type(message) => PolyError::Type(message),
                crate::Error::InvalidArgument(message) => PolyError::Value(message),
                crate::Error::Memory => PolyError::Memory,
                crate::Error::ShiftOverflow => PolyError::ShiftOverflow,
                crate::Error::Overflow(message) => PolyError::Overflow(message),
                error => {
                    crate::build::defer_error(error.clone());
                    PolyError::Other(error.to_string())
                }
            })?;
        match relation.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => {
                let _digits = crate::display::digits::DecimalDigitsGuard::for_host();
                Err(PolyError::Type(format!(
                    "cannot determine truth value of Relational: {relation}"
                )))
            }
        }
    }
    fn to_ground(&self, a: &ExElem, k: &Dom) -> bela_polys::domain::PResult<Coef> {
        let e = ex_expr(a);
        match (e.as_number(), k) {
            (Some(Number::Integer(_)), _) | (Some(Number::Rational(_)), Dom::QQ) => {
                expr_to_coef(&e, k).map_err(|e| PolyError::Other(e.to_string()))
            }
            _ => Err(PolyError::Other(format!(
                "can't convert {} to {}",
                to_str(&e),
                k.name()
            ))),
        }
    }
    fn add(&self, a: &ExElem, b: &ExElem) -> ExElem {
        if self.is_zero_elem(b) {
            return a.clone();
        }
        if self.is_zero_elem(a) {
            return b.clone();
        }
        self.simplify(self.op(self.0.py_add(&ex_expr(a), &ex_expr(b))))
    }
    fn sub(&self, a: &ExElem, b: &ExElem) -> ExElem {
        if self.is_zero_elem(b) {
            return a.clone();
        }
        if self.is_zero_elem(a) {
            return self.neg(b);
        }
        self.simplify(self.op(self.0.py_sub(&ex_expr(a), &ex_expr(b))))
    }
    fn mul(&self, a: &ExElem, b: &ExElem) -> ExElem {
        if self.is_zero_elem(a) || self.is_zero_elem(b) {
            return self.int_elem(&BigInt::zero());
        }
        let (x, y) = (ex_expr(a), ex_expr(b));
        if x.as_number().is_some() && y.as_number().is_some() {
            return ex_elem(self.op(self.0.py_mul(&x, &y)));
        }
        self.simplify(self.op(self.0.py_mul(&x, &y)))
    }
    fn div(&self, a: &ExElem, b: &ExElem) -> ExElem {
        self.simplify(self.op(self.0.py_div(&ex_expr(a), &ex_expr(b))))
    }
    fn neg(&self, a: &ExElem) -> ExElem {
        ex_elem(self.op(self.0.py_neg(&ex_expr(a))))
    }
    fn abs(&self, a: &ExElem) -> ExElem {
        ex_elem(self.0.func_(crate::Func::Abs, vec![ex_expr(a)]))
    }
    fn pow(&self, a: &ExElem, n: usize) -> ExElem {
        self.simplify(self.op(self.0.py_pow(&ex_expr(a), &self.0.int(n as i64))))
    }
    fn is_zero(&self, a: &ExElem) -> bool {
        a.0.is_zero()
    }
    fn is_negative(&self, a: &ExElem) -> bool {
        self.0.could_extract_minus_sign(&ex_expr(a))
    }
    fn is_positive(&self, a: &ExElem) -> bool {
        self.coeff_fact(a, crate::assume::Fact::Positive)
    }
    fn is_nonnegative(&self, a: &ExElem) -> bool {
        self.coeff_fact(a, crate::assume::Fact::Nonnegative)
    }
    fn is_nonpositive(&self, a: &ExElem) -> bool {
        self.coeff_fact(a, crate::assume::Fact::Nonpositive)
    }
    fn lt(&self, a: &ExElem, b: &ExElem) -> bool {
        a.0.sort_cmp(&*b.0) == Ordering::Less
    }
    fn numer(&self, a: &ExElem) -> ExElem {
        ex_elem(self.0.as_numer_denom(&ex_expr(a)).0)
    }
    fn denom(&self, a: &ExElem) -> ExElem {
        ex_elem(self.0.as_numer_denom(&ex_expr(a)).1)
    }
    fn lcm(&self, a: &ExElem, b: &ExElem) -> ExElem {
        let (x, y) = (ex_expr(a), ex_expr(b));
        let r = self
            .0
            .poly_lcm(&x, &y, &[])
            .unwrap_or_else(|_| self.0.mul_(vec![x, y]));
        ex_elem(r)
    }
}

impl CoreEx {
    /// `a.ex.as_coeff_mul()[0].is_<fact>`.
    fn coeff_fact(&self, a: &ExElem, f: crate::assume::Fact) -> bool {
        let c = self.0.as_coeff_mul(&ex_expr(a)).0.expr(&self.0);
        crate::assume::ask(&c, f) == Some(true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyExContext {
    /// The `EX` domain over this context.
    fn ex_domain(&self) -> Dom;
    /// `expand(e, mul=True, deep=False)` with the other hints off: the
    /// top-level `Mul._eval_expand_mul` until nothing changes.
    fn expand_mul_top(&self, e: &Expr) -> Expr;
}

impl PolyExContext for crate::Context {
    fn ex_domain(&self) -> Dom {
        Dom::EX(ExDomain(std::sync::Arc::new(CoreEx(self.clone()))))
    }
    fn expand_mul_top(&self, e: &Expr) -> Expr {
        let mut e = e.clone();
        while let Node::Mul(_) = e.node() {
            let next = self.expand_mul_method(&e);
            if next == e {
                break;
            }
            e = next;
        }
        e
    }
}
