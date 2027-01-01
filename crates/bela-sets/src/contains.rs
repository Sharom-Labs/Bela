//! Membership: `Set._contains`, `Set.contains`, `Set.__contains__`, and
//! `Eq` between sets (`sympy/sets/handlers/comparison.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{is_finiteset, is_interval, is_set, lazy_and, set_kind};
use crate::assume::{facts, fuzzy_and, fuzzy_or};
use crate::build::logic::is_expr;
pub use crate::build::set_support::fuzzy_bool;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};
use crate::set_node::host_member;

/// `fuzzy_bool` of an optional result (`None` stays unknown).
pub(crate) fn fuzzy_opt(e: &Option<Expr>) -> Option<bool> {
    e.as_ref().and_then(fuzzy_bool)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContainsContext {
    /// `s._contains(other)`: a Boolean, or `None` when unknown.
    fn set_contains_raw(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// `s.contains(other)`: `true`, `false`, a Boolean condition, or
    /// `Contains(other, s)` when unknown.
    fn sets_set_contains(&self, s: &Expr, other: &Expr) -> Result<Expr>;
    /// `other in s` (`Set.__contains__`): `TypeError` unless decided.
    fn sets_set_in(&self, s: &Expr, other: &Expr) -> Result<bool>;
    /// `is_eq(lhs, rhs)` when either side is a set: the `_eval_Eq` and
    /// `_eval_is_eq` rules. `None` leaves `Eq` unevaluated.
    fn sets_set_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>>;
}

impl ContainsContext for crate::Context {
    fn set_contains_raw(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let Some(k) = set_kind(s) else {
            return Err(Error::Type(format!("{s} is not a Set")));
        };
        if let Some(known) = host_member(s, &["_contains"], std::slice::from_ref(other)) {
            return known;
        }
        if let Node::Symbol(symbol) = other.node()
            && let Some(domain) = symbol.declared_domain()
            && (self.set_eq(domain, s)
                || (self.free_symbols(s).is_empty()
                    && self.set_is_subset(domain, s)? == Some(true)))
        {
            return Ok(Some(self.boolean(true)));
        }
        let f = facts(other);
        Ok(match k {
            Compound::Ext(h) if h.family == crate::ext::families::PRIME_SETS => {
                Some(crate::primes::membership(self, s, other)?)
            }
            Compound::Ext(h) if h.family == crate::ext::families::NATIVE_NUMBER_SETS => {
                crate::native_numbers::membership(self, h, other)?
            }
            Compound::Ext(h)
                if let Some(r) = crate::ext::family(h.family).set_contains(self, s, other) =>
            {
                Some(self.boolean(r?))
            }
            Compound::MatrixSet => self.tfn(self.matrix_set_contains(s, other)?),
            Compound::EmptySet => Some(self.boolean(false)),
            Compound::UniversalSet => Some(self.boolean(true)),
            Compound::Interval | Compound::Reals => {
                let has_zoo = crate::traverse::post_order(std::slice::from_ref(other))
                    .iter()
                    .any(|n| matches!(n.node(), Node::Special(Special::ComplexInfinity)));
                if !is_expr(other)
                    || matches!(other.node(), Node::Special(Special::NaN))
                    || f.real() == Some(false)
                    || has_zoo
                    || (f.real().is_none()
                        && crate::numeric::refuted_by_value(other, &[crate::assume::Fact::Real]))
                {
                    return Ok(Some(self.boolean(false)));
                }
                let iv = self.iv(s).expect("interval");
                if super::is_neg_oo(&iv.start) && super::is_oo(&iv.end) {
                    if let Some(r) = f.real() {
                        return Ok(Some(self.boolean(r)));
                    }
                }
                // self.as_relational(d).subs(d, other) with a Dummy d: a
                // Symbol start gives `d >= start`, by Python's reflection.
                let right = if iv.ro {
                    self.relational(Compound::StrictLessThan, other, &iv.end)?
                } else {
                    self.relational(Compound::LessThan, other, &iv.end)?
                };
                let left = match (crate::order::class_name(&iv.start) == "Symbol", iv.lo) {
                    (true, true) => {
                        self.relational(Compound::StrictGreaterThan, other, &iv.start)?
                    }
                    (true, false) => self.relational(Compound::GreaterThan, other, &iv.start)?,
                    (false, true) => self.relational(Compound::StrictLessThan, &iv.start, other)?,
                    (false, false) => self.relational(Compound::LessThan, &iv.start, other)?,
                };
                let inside = self.and_or(true, vec![left, right])?;
                // The imaginary parts of the terms of a number can cancel.
                if fuzzy_bool(&inside).is_none()
                    && f.real().is_none()
                    && crate::assume::is_number(other)
                {
                    let (re, im) = self.as_real_imag_pub(other)?;
                    if (facts(&im).zero() == Some(true) || self.vanishes(&im)? == Some(true))
                        && re != *other
                        && facts(&re).real() == Some(true)
                    {
                        return self.set_contains_raw(s, &re);
                    }
                }
                Some(inside)
            }
            Compound::FiniteSet => {
                if self.elements(s).iter().any(|e| self.hash_eq(e, other)) {
                    Some(self.boolean(true))
                } else {
                    let eqs = self
                        .elements(s)
                        .iter()
                        .map(|e| self.relational(Compound::Equality, e, other))
                        .collect::<Result<Vec<_>>>()?;
                    Some(self.and_or(false, eqs)?)
                }
            }
            Compound::Union => {
                let parts = s
                    .args()
                    .iter()
                    .map(|x| self.set_contains(x, other))
                    .collect::<Result<Vec<_>>>()?;
                Some(self.and_or(false, parts)?)
            }
            Compound::Intersection => {
                let parts = s
                    .args()
                    .iter()
                    .map(|x| self.set_contains(x, other))
                    .collect::<Result<Vec<_>>>()?;
                Some(self.and_or(true, parts)?)
            }
            Compound::Complement => {
                let a = self.set_contains(&s.args()[0], other)?;
                let b = self.set_contains(&s.args()[1], other)?;
                let nb = self.not(&b)?;
                Some(self.and_or(true, vec![a, nb])?)
            }
            Compound::SymmetricDifference => {
                return Err(Error::NotImplemented(
                    "SymmetricDifference._contains".into(),
                ));
            }
            Compound::ProductSet => {
                if matches!(other.node(), Node::Symbol(_)) {
                    return Ok(None);
                }
                match other.node() {
                    Node::Compound(Compound::Tuple, xs) if xs.len() == s.args().len() => {
                        let parts = s
                            .args()
                            .iter()
                            .zip(xs.iter())
                            .map(|(a, e)| self.set_contains(a, e))
                            .collect::<Result<Vec<_>>>()?;
                        Some(self.and_or(true, parts)?)
                    }
                    _ => Some(self.boolean(false)),
                }
            }
            Compound::Naturals | Compound::Naturals0 => {
                if !is_expr(other) {
                    return Ok(Some(self.boolean(false)));
                }
                let pos = if k == Compound::Naturals {
                    f.positive()
                } else {
                    f.nonnegative()
                };
                if k == Compound::Naturals {
                    if pos == Some(true) && f.integer() == Some(true) {
                        Some(self.boolean(true))
                    } else if f.integer() == Some(false) || pos == Some(false) {
                        Some(self.boolean(false))
                    } else {
                        None
                    }
                } else if f.integer() == Some(true) && pos == Some(true) {
                    Some(self.boolean(true))
                } else if f.integer() == Some(false) || pos == Some(false) {
                    Some(self.boolean(false))
                } else {
                    None
                }
            }
            Compound::Integers => {
                if !is_expr(other) {
                    return Ok(Some(self.boolean(false)));
                }
                self.tfn(f.integer())
            }
            Compound::Rationals => {
                if !is_expr(other) {
                    return Ok(Some(self.boolean(false)));
                }
                self.tfn(f.rational())
            }
            Compound::Complexes => {
                // ComplexRegion._contains, rectangular, psets = (Reals x Reals,)
                let is_tuple = matches!(other.node(), Node::Compound(Compound::Tuple, _));
                if is_tuple && other.args().len() != 2 {
                    return Err(Error::InvalidArgument("expecting Tuple of length 2".into()));
                }
                if !(is_expr(other) || is_tuple) {
                    return Ok(Some(self.boolean(false)));
                }
                let (re, im) = if is_tuple {
                    (other.args()[0].clone(), other.args()[1].clone())
                } else {
                    self.as_real_imag_pub(other)?
                };
                let r = self.reals();
                let a = super::contains::fuzzy_opt(&self.set_contains_raw(&r, &re)?);
                let b = super::contains::fuzzy_opt(&self.set_contains_raw(&r, &im)?);
                self.tfn(fuzzy_or([fuzzy_and([a, b])]))
            }
            Compound::Range => self.range_contains(s, other)?,
            Compound::ConditionSet => self.condition_set_contains(s, other)?,
            Compound::DisjointUnion => self.disjoint_union_contains(s, other)?,
            Compound::PowerSet => self.power_set_contains(s, other)?,
            Compound::ImageSet => self.imageset_contains(s, other)?,
            Compound::CartesianComplexRegion | Compound::PolarComplexRegion => {
                self.complex_region_contains(s, other)?
            }
            _ => {
                return Err(Error::NotImplemented(format!(
                    "{}._contains",
                    crate::order::class_name(s)
                )));
            }
        })
    }
    fn sets_set_contains(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        crate::install();
        self.check_all([s, other])?;
        match self.set_contains_raw(s, other)? {
            None => Ok(self.set_raw(Compound::Contains, vec![other.clone(), s.clone()])),
            Some(c) => Ok(c),
        }
    }
    fn sets_set_in(&self, s: &Expr, other: &Expr) -> Result<bool> {
        crate::install();
        self.check_all([s, other])?;
        let c = self.set_contains_raw(s, other)?;
        match fuzzy_opt(&c) {
            Some(b) => Ok(b),
            None => Err(Error::Type(format!(
                "did not evaluate to a bool: {}",
                c.map_or("None".to_string(), |c| crate::display::to_str(&c))
            ))),
        }
    }
    fn sets_set_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>> {
        crate::install();
        // Interval._eval_Eq, on either side
        for (a, b) in [(lhs, rhs), (rhs, lhs)] {
            if is_interval(a) && !is_set(b) {
                return Ok(Some(self.boolean(false)));
            }
        }
        for (a, b) in [(lhs, rhs), (rhs, lhs)] {
            if let Some(r) = self.set_eval_is_eq(a, b)? {
                return Ok(Some(r));
            }
        }
        if self.set_eq(lhs, rhs) {
            return Ok(Some(self.boolean(true)));
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContainsContextInternal {
    fn tfn(&self, v: Option<bool>) -> Option<Expr>;
    /// Whether an interval certainly has more than one element.
    fn interval_has_length(&self, s: &Expr) -> Result<bool>;
    /// The `_eval_is_eq` dispatch for a set on the left.
    fn set_eval_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>>;
}

impl ContainsContextInternal for crate::Context {
    fn tfn(&self, v: Option<bool>) -> Option<Expr> {
        v.map(|b| self.boolean(b))
    }
    fn interval_has_length(&self, s: &Expr) -> Result<bool> {
        let Some(iv) = self.iv(s) else {
            return Ok(false);
        };
        // Ends that can't be compared leave it open.
        match self.relational(Compound::StrictLessThan, &iv.start, &iv.end) {
            Ok(longer) => Ok(super::fuzzy_bool(&longer) == Some(true)),
            Err(Error::Type(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn set_eval_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>> {
        if !is_set(lhs) {
            return Ok(None);
        }
        if !is_set(rhs) {
            return Ok(Some(self.boolean(false)));
        }
        for (a, b) in [(lhs, rhs), (rhs, lhs)] {
            if is_interval(a) && is_finiteset(b) {
                // With symbols, the interval may be a single point.
                return Ok(self.interval_has_length(a)?.then(|| self.boolean(false)));
            }
        }
        if is_interval(lhs) && is_interval(rhs) {
            let (a, b) = (self.iv(lhs).unwrap(), self.iv(rhs).unwrap());
            let parts = vec![
                self.relational(Compound::Equality, &a.start, &b.start)?,
                self.relational(Compound::Equality, &a.end, &b.end)?,
                self.boolean(a.lo == b.lo),
                self.boolean(a.ro == b.ro),
            ];
            let same = self.and_or(true, parts)?;
            // Two empty intervals are equal whatever their ends are.
            let certain = same == self.boolean(true)
                || self.sets_set_is_empty(lhs)? == Some(false)
                || self.sets_set_is_empty(rhs)? == Some(false);
            return Ok(certain.then_some(same));
        }
        if is_finiteset(lhs) && is_finiteset(rhs) {
            let (s, o) = (self.elements(lhs), self.elements(rhs));
            let sides = [(o, s, lhs), (s, o, rhs)];
            let r = lazy_and(sides, |(from, other, set)| {
                let only = from
                    .iter()
                    .filter(|e| !other.iter().any(|x| self.hash_eq(x, e)));
                lazy_and(only, |e| Ok(fuzzy_opt(&self.set_contains_raw(set, e)?)))
            })?;
            return Ok(self.tfn(r));
        }
        let pset = |e: &Expr| set_kind(e) == Some(Compound::ProductSet);
        if pset(lhs) && pset(rhs) {
            if lhs.args().len() != rhs.args().len() {
                return Ok(Some(self.boolean(false)));
            }
            let r = lazy_and(lhs.args().iter().zip(rhs.args()), |(x, y)| {
                Ok(fuzzy_bool(&self.relational(Compound::Equality, x, y)?))
            })?;
            return Ok(self.tfn(r));
        }
        let r = lazy_and([(lhs, rhs), (rhs, lhs)], |(a, b)| self.set_is_subset(a, b))?;
        Ok(self.tfn(r))
    }
}
