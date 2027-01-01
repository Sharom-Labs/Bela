//! `sympy/calculus/accumulationbounds.py`: `AccumulationBounds(min, max)`
//! (`AccumBounds`), a real interval that takes part in arithmetic as an
//! expression, as the value of a function over a range of arguments
//! (`sin(oo)` is `AccumBounds(-1, 1)`).
//!
//! - this module: the constructor and its helpers;
//! - [`arith`]: `+`, `-`, `*`, `/` and `abs` (the `__add__`, ... methods);
//! - [`power`]: `**` either way (`__pow__`, `__rpow__`);
//! - [`compare`]: comparisons, `in`, `intersection` and `union`;
//! - [`flatten`]: what `Add.flatten` and `Mul.flatten` do with bounds;
//! - [`funcs`]: the functions that evaluate at bounds (`exp`, `sin`, ...).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

pub mod arith;
pub mod compare;
pub mod flatten;
pub mod funcs;
pub mod power;

use crate::assume::{Fact, ask, is_number};
use crate::build::compare::is_comparable;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};

/// Whether `e` is an `AccumulationBounds`.
pub fn is_accum(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::AccumBounds, _))
}

/// Whether `e` is bounds, or a product with bounds among its factors.
pub(crate) fn is_accum_or_has(e: &Expr) -> bool {
    is_accum(e) || (matches!(e.node(), Node::Mul(_)) && e.args().iter().any(is_accum))
}

/// Whether `e` has an `AccumulationBounds` among its arguments (or is
/// one).
pub(crate) fn has_accum_arg(e: &Expr) -> bool {
    is_accum(e) || e.args().iter().any(is_accum)
}

pub(crate) fn is_oo(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::Infinity))
}

pub(crate) fn is_noo(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NegativeInfinity))
}

/// `e.is_<fact>` is True.
pub(crate) fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// The bounds of an `AccumulationBounds`.
pub fn bounds(e: &Expr) -> (&Expr, &Expr) {
    (&e.args()[0], &e.args()[1])
}

impl Context {
    /// `AccumBounds(min, max)`: `max` itself when the bounds are equal.
    pub fn accum_new(&self, min: &Expr, max: &Expr) -> Result<Expr> {
        // `AccumBounds(r*B, r*B + 1)` with bounds `B` has bounds for ends as soon
        // as `r` is a number: it reaches from their lowest to their highest end.
        let end = |e: &Expr, i: usize| match e.node() {
            Node::Compound(Compound::AccumBounds, ends) => ends[i].clone(),
            _ => e.clone(),
        };
        let (min, max) = (&end(min, 0), &end(max, 1));
        if !t(min, Fact::ExtendedReal) || !t(max, Fact::ExtendedReal) {
            return Err(Error::InvalidArgument(
                "Only real AccumulationBounds are supported".into(),
            ));
        }
        if max == min {
            return Ok(max.clone());
        }
        let bad = if is_number(max) && is_number(min) {
            is_comparable(max) && is_comparable(min) && self.is_lt(max, min) == Some(true)
        } else {
            t(&self.sub_(max, min), Fact::ExtendedNegative)
        };
        if bad {
            return Err(Error::InvalidArgument(
                "Lower limit should be smaller than upper limit".into(),
            ));
        }
        Ok(self.accum_raw(min, max))
    }

    /// The `AccumulationBounds(min, max)` node, unchecked.
    pub(crate) fn accum_raw(&self, min: &Expr, max: &Expr) -> Expr {
        self.intern(Node::Compound(
            Compound::AccumBounds,
            vec![min.clone(), max.clone()].into(),
        ))
    }

    /// `AccumBounds(-oo, oo)`.
    pub(crate) fn accum_all(&self) -> Expr {
        self.accum_raw(&self.neg_oo(), &self.oo())
    }

    /// `bool(rel)` for a relational built and evaluated from `lhs`, `rhs`:
    /// Python raises `TypeError` when its truth is undetermined.
    pub(crate) fn cmp_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool> {
        let r = self.relational(k, lhs, rhs)?;
        self.rel_truth(&r)
    }

    /// `Min(*args)`.
    pub(crate) fn min_of(&self, args: Vec<Expr>) -> Expr {
        self.func_(crate::expr::Func::Min, args)
    }

    /// `Max(*args)`.
    pub(crate) fn max_of(&self, args: Vec<Expr>) -> Expr {
        self.func_(crate::expr::Func::Max, args)
    }
}
