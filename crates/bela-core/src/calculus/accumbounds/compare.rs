//! Comparisons with `AccumulationBounds` (the `_eval_is_ge` handlers that
//! `is_ge`, and so every inequality, consults first), and
//! `AccumBounds.__contains__`, `intersection` and `union`.

use super::{bounds, is_accum, is_noo, is_oo, t};
use crate::assume::Fact;
use crate::build::compare::is_comparable;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};

fn invalid(e: &Expr) -> Error {
    // `type(other)` as Python prints it.
    Error::Type(format!(
        "Invalid comparison of {} {e}",
        crate::order::type_repr::class_type_repr(e)
    ))
}

impl Context {
    /// `_eval_is_ge(lhs, rhs)` when either side is an `AccumulationBounds`:
    /// `Err` for a comparison with a nonreal expression, `Ok(None)` when
    /// undecided (and for other arguments).
    pub(crate) fn accum_is_ge(&self, lhs: &Expr, rhs: &Expr) -> Result<Option<bool>> {
        match (is_accum(lhs), is_accum(rhs)) {
            (true, true) => {
                let ((llo, lhi), (rlo, rhi)) = (bounds(lhs), bounds(rhs));
                if self.is_ge(llo, rhi) == Some(true) {
                    return Ok(Some(true));
                }
                if self.is_lt(lhi, rlo) == Some(true) {
                    return Ok(Some(false));
                }
                Ok(None)
            }
            (true, false) => {
                if !t(rhs, Fact::ExtendedReal) {
                    return Err(invalid(rhs));
                }
                let (lo, hi) = bounds(lhs);
                if is_comparable(rhs) {
                    if self.is_ge(lo, rhs) == Some(true) {
                        return Ok(Some(true));
                    }
                    if self.is_lt(hi, rhs) == Some(true) {
                        return Ok(Some(false));
                    }
                }
                Ok(None)
            }
            (false, true) => {
                if !t(lhs, Fact::ExtendedReal) {
                    return Err(invalid(lhs));
                }
                let (lo, hi) = bounds(rhs);
                if is_comparable(lhs) {
                    if self.is_le(hi, lhs) == Some(true) {
                        return Ok(Some(true));
                    }
                    if self.is_gt(lo, lhs) == Some(true) {
                        return Ok(Some(false));
                    }
                }
                Ok(None)
            }
            (false, false) => Ok(None),
        }
    }

    /// `other in AccumBounds(...)`; `TypeError` when undecided.
    pub fn accum_contains(&self, s: &Expr, other: &Expr) -> Result<bool> {
        let (lo, hi) = bounds(s);
        if is_oo(other) || is_noo(other) {
            return Ok(is_noo(lo) || is_oo(hi));
        }
        let a = self.relational(Compound::LessThan, lo, other)?;
        let b = self.relational(Compound::GreaterThan, hi, other)?;
        let rv = self.and_or(true, vec![a, b])?;
        match rv.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(Error::Type("input failed to evaluate".into())),
        }
    }

    /// `AccumBounds.intersection(other)` for bounds or a `FiniteSet`.
    /// `Ok(None)` where SymPy returns `None`.
    pub fn accum_intersection(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        use Compound::{LessThan as Le, StrictGreaterThan as Gt, StrictLessThan as Lt};
        if crate::set_node::set_kind(other) == Some(Compound::FiniteSet) {
            let mut fin = self.empty_set();
            for i in self.elements(other).to_vec() {
                if self.accum_contains(s, &i)? {
                    let one = self.finite_set(vec![i], true)?;
                    fin = self.union2(&fin, &one)?;
                }
            }
            return Ok(Some(fin));
        }
        if !is_accum(other) {
            return Err(Error::Type(
                "Input must be AccumulationBounds or FiniteSet object".into(),
            ));
        }
        let ((lo, hi), (olo, ohi)) = (bounds(s), bounds(other));
        if self.cmp_truth(Lt, hi, olo)? || self.cmp_truth(Gt, lo, ohi)? {
            return Ok(Some(self.empty_set()));
        }
        if self.cmp_truth(Le, lo, olo)? {
            if self.cmp_truth(Le, hi, ohi)? {
                return self.accum_new(olo, hi).map(Some);
            }
            if self.cmp_truth(Gt, hi, ohi)? {
                return Ok(Some(other.clone()));
            }
        }
        if self.cmp_truth(Le, olo, lo)? {
            if self.cmp_truth(Le, ohi, hi)? {
                return self.accum_new(lo, ohi).map(Some);
            }
            if self.cmp_truth(Gt, ohi, hi)? {
                return Ok(Some(s.clone()));
            }
        }
        Ok(None)
    }

    /// `AccumBounds.union(other)` for bounds that overlap.
    pub fn accum_union(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        use Compound::{GreaterThan as Ge, LessThan as Le};
        if !is_accum(other) {
            return Err(Error::Type(
                "Input must be AccumulationBounds or FiniteSet object".into(),
            ));
        }
        let ((lo, hi), (olo, ohi)) = (bounds(s), bounds(other));
        let top = || self.max_of(vec![hi.clone(), ohi.clone()]);
        if self.cmp_truth(Le, lo, olo)? && self.cmp_truth(Ge, hi, olo)? {
            return self.accum_new(lo, &top()).map(Some);
        }
        if self.cmp_truth(Le, olo, lo)? && self.cmp_truth(Ge, ohi, lo)? {
            return self.accum_new(olo, &top()).map(Some);
        }
        Ok(None)
    }
}
