//! `Set.is_subset` and `sympy/sets/handlers/issubset.py`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{fuzzy_bool, is_finiteset, is_interval, is_set, lazy_and, set_kind};
use crate::assume::{facts, fuzzy_and, fuzzy_not, fuzzy_or};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr};
use crate::set_node::host_fact;

#[cfg(test)]
#[path = "subset/endpoint_tests.rs"]
mod endpoint_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SubsetContext {
    /// `a.is_subset(b)`.
    fn sets_set_is_subset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// `a.is_proper_subset(b)`.
    fn set_is_proper_subset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
}

impl SubsetContext for crate::Context {
    fn sets_set_is_subset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        crate::install();
        self.check_all([a, b])?;
        if !is_set(a) {
            // `a.is_subset(b)` of a non-set: SymPy's objects lack the method.
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_subset'",
                crate::order::class_name(a)
            )));
        }
        if set_kind(a) == Some(Compound::Union) {
            // Union.is_subset
            return lazy_and(a.args(), |s| self.set_is_subset(s, b));
        }
        if !is_set(b) {
            return Err(Error::InvalidArgument(format!("Unknown argument '{b}'")));
        }
        if self.set_eq(a, b) {
            return Ok(Some(true));
        }
        let is_empty = self.set_is_empty(a)?;
        if is_empty == Some(true) {
            return Ok(Some(true));
        }
        if fuzzy_not(is_empty) == Some(true) && self.set_is_empty(b)? == Some(true) {
            return Ok(Some(false));
        }
        if self.set_is_finite_set(a)? == Some(false) && self.set_is_finite_set(b)? == Some(true) {
            return Ok(Some(false));
        }
        if let Some(r) = self.eval_is_subset(a, b)? {
            return Ok(Some(r));
        }
        if let Some(r) = self.eval_is_superset(b, a)? {
            return Ok(Some(r));
        }
        if let Some(r) = self.is_subset_sets(a, b)? {
            return Ok(Some(r));
        }
        // Upstream 4236dda95d: a subset query must not construct an
        // intersection to guess its answer. That can force unknown endpoint
        // comparisons (or recursively ask the same subset question).
        Ok(None)
    }
    fn set_is_proper_subset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        crate::install();
        if !is_set(b) {
            return Err(Error::InvalidArgument(format!("Unknown argument '{b}'")));
        }
        if self.set_eq(a, b) {
            return Ok(Some(false));
        }
        self.set_is_subset(a, b)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SubsetContextInternal {
    /// `self._eval_is_subset(other)`.
    fn eval_is_subset(&self, s: &Expr, other: &Expr) -> Result<Option<bool>>;
    /// `self._eval_is_superset(other)`.
    fn eval_is_superset(&self, s: &Expr, other: &Expr) -> Result<Option<bool>>;
    /// The `Range` that `Naturals`, `Naturals0` or `Integers` stands for in
    /// subset tests.
    fn range_of_singleton(&self, k: Compound) -> Result<Expr>;
    /// The `is_subset_sets` dispatch.
    fn is_subset_sets(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// The same for an `a` with elements.
    fn nonempty_is_subset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// Whether `s` is an interval with two finite numbers as ends.
    fn is_bounded_interval(&self, s: &Expr) -> Result<bool>;
    /// `is_subset_sets(Interval, Union)`.
    fn interval_subset_union(&self, ia: &super::Iv, b: &Expr) -> Result<Option<bool>>;
}

impl SubsetContextInternal for crate::Context {
    fn eval_is_subset(&self, s: &Expr, other: &Expr) -> Result<Option<bool>> {
        if let Some(known) = host_fact(s, &["_eval_is_subset"], std::slice::from_ref(other)) {
            return known;
        }
        Ok(match set_kind(s) {
            Some(Compound::FiniteSet) => lazy_and(self.elements(s), |e| {
                Ok(super::contains::fuzzy_opt(
                    &self.set_contains_raw(other, e)?,
                ))
            })?,
            Some(k @ (Compound::Naturals | Compound::Naturals0 | Compound::Integers)) => {
                let r = self.range_of_singleton(k)?;
                self.set_is_subset(&r, other)?
            }
            Some(Compound::Complement) => {
                (self.set_is_subset(&s.args()[0], other)? == Some(true)).then_some(true)
            }
            Some(Compound::Intersection) => {
                // An intersection is contained in every operand and hence
                // in any proven superset of an operand. Failure to prove
                // that implication says nothing about the intersection.
                let mut contained = None;
                for operand in s.args() {
                    if self.set_is_subset(operand, other)? == Some(true) {
                        contained = Some(true);
                        break;
                    }
                }
                contained
            }
            Some(Compound::PowerSet) => self.power_set_is_subset(s, other)?,
            _ => None,
        })
    }
    fn eval_is_superset(&self, s: &Expr, other: &Expr) -> Result<Option<bool>> {
        if let Some(known) = host_fact(s, &["_eval_is_superset"], std::slice::from_ref(other)) {
            return known;
        }
        Ok(match set_kind(s) {
            Some(Compound::UniversalSet) => Some(true),
            Some(Compound::Complement) if is_interval(other) && is_interval(&s.args()[1]) => {
                // A is contained in C \ D when A is contained in C and
                // the two intervals A and D are provably disjoint. Use the
                // direct interval kernel, not the recursive intersection
                // constructor removed from the general subset fallback.
                if self.set_is_subset(other, &s.args()[0])? == Some(true)
                    && self
                        .intersection_sets(other, &s.args()[1])?
                        .is_some_and(|intersection| {
                            set_kind(&intersection) == Some(Compound::EmptySet)
                        })
                {
                    Some(true)
                } else {
                    None
                }
            }
            Some(Compound::Complement) if is_interval(other) && is_finiteset(&s.args()[1]) => {
                // A ⊆ C \ D if A ⊆ C and every excluded point is
                // provably outside A. Unknown membership is not disjointness.
                if self.set_is_subset(other, &s.args()[0])? == Some(true)
                    && lazy_and(self.elements(&s.args()[1]), |point| {
                        Ok(fuzzy_not(super::contains::fuzzy_opt(
                            &self.set_contains_raw(other, point)?,
                        )))
                    })? == Some(true)
                {
                    Some(true)
                } else {
                    None
                }
            }
            Some(Compound::Complement) if self.is_bounded_interval(other)? => {
                // Only finitely many members of a periodic family are in a
                // bounded interval.
                let apart = self.set_is_subset(other, &s.args()[0])? == Some(true)
                    && set_kind(&self.intersect2(other, &s.args()[1])?)
                        == Some(Compound::EmptySet);
                apart.then_some(true)
            }
            Some(Compound::Union) => {
                let mut contains = false;
                for part in s.args() {
                    if self.set_is_subset(other, part)? == Some(true) {
                        contains = true;
                        break;
                    }
                }
                contains.then_some(true)
            }
            Some(k @ (Compound::Naturals | Compound::Naturals0 | Compound::Integers)) => {
                let r = self.range_of_singleton(k)?;
                self.set_is_subset(other, &r)?
            }
            _ => None,
        })
    }
    fn is_bounded_interval(&self, s: &Expr) -> Result<bool> {
        Ok(is_interval(s)
            && [self.set_inf(s)?, self.set_sup(s)?].iter().all(|end| {
                facts(end).finite() == Some(true) && self.free_symbols(end).is_empty()
            }))
    }
    fn range_of_singleton(&self, k: Compound) -> Result<Expr> {
        let (a, b) = match k {
            Compound::Naturals => (self.one(), self.oo()),
            Compound::Naturals0 => (self.zero(), self.oo()),
            _ => (self.neg_oo(), self.oo()),
        };
        self.range_new(&[a, b, self.one()])
    }
    fn is_subset_sets(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        let answer = self.nonempty_is_subset(a, b)?;
        if answer != Some(false) {
            return Ok(answer);
        }
        // The empty set is a subset of every set, and symbolic ends may make
        // `a` empty, or a single point of a finite part of `b`.
        let certain = match set_kind(a) {
            Some(Compound::Interval) if matches!(set_kind(b), Some(Compound::Union)) => {
                self.interval_has_length(a)?
            }
            Some(Compound::Interval | Compound::Range | Compound::ProductSet) => {
                self.set_is_empty(a)? == Some(false)
            }
            _ => true,
        };
        Ok(certain.then_some(false))
    }
    fn nonempty_is_subset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        let (ka, kb) = (set_kind(a).unwrap(), set_kind(b).unwrap());
        let range = |k: Compound| k == Compound::Range;
        if is_interval(a) {
            // Every interval consists of real elements, including intervals
            // with symbolic endpoints. Reals are a subset of Complexes;
            // this is not restricted to the full real-line singleton.
            if matches!(kb, Compound::Reals | Compound::Complexes) {
                return Ok(Some(true));
            }
            let ia = self.iv(a).unwrap();
            if is_interval(b) {
                let ib = self.iv(b).unwrap();
                if fuzzy_bool(&self.relational(Compound::StrictLessThan, &ia.start, &ib.start)?)
                    == Some(true)
                {
                    return Ok(Some(false));
                }
                if fuzzy_bool(&self.relational(Compound::StrictGreaterThan, &ia.end, &ib.end)?)
                    == Some(true)
                {
                    return Ok(Some(false));
                }
                // Each endpoint has its own inclusion constraint. A strict
                // separation at one end makes that end's openness irrelevant,
                // even when the other endpoints coincide (including infinity).
                let lower = if ia.lo || !ib.lo {
                    Compound::GreaterThan
                } else {
                    Compound::StrictGreaterThan
                };
                let upper = if ia.ro || !ib.ro {
                    Compound::LessThan
                } else {
                    Compound::StrictLessThan
                };
                let start = fuzzy_bool(&self.relational(lower, &ia.start, &ib.start)?);
                let end = fuzzy_bool(&self.relational(upper, &ia.end, &ib.end)?);
                return Ok(fuzzy_and([start, end]));
            }
            if is_finiteset(b) {
                let m = self.set_measure(a)?;
                if fuzzy_not(facts(&m).zero()) == Some(true) {
                    return Ok(Some(false));
                }
                return Ok(None);
            }
            if kb == Compound::Union {
                for part in b.args() {
                    if self.set_is_subset(a, part)? == Some(true) {
                        return Ok(Some(true));
                    }
                }
                return self.interval_subset_union(&ia, b);
            }
            if range(kb) || kb == Compound::Rationals {
                let m = self.set_measure(a)?;
                if facts(&m).extended_nonzero() == Some(true) {
                    return Ok(Some(false));
                }
                return Ok(None);
            }
            return Ok(None);
        }
        if range(ka) {
            if range(kb) {
                let (ra, rb) = (a.args(), b.args());
                if ra[2].is_one() && rb[2].is_one() {
                    let x = fuzzy_bool(&self.relational(Compound::GreaterThan, &ra[0], &rb[0])?);
                    let y = fuzzy_bool(&self.relational(Compound::LessThan, &ra[1], &rb[1])?);
                    return Ok(fuzzy_and([x, y]));
                }
                return Ok(None);
            }
            if is_interval(b) {
                return self.range_subset_interval(a, b);
            }
            if is_finiteset(b) {
                return self.range_subset_finiteset(a, b);
            }
            if matches!(kb, Compound::Complexes | Compound::Rationals) {
                return Ok(Some(true));
            }
            return Ok(None);
        }
        if ka == Compound::Complexes && (is_interval(b) || range(kb) || kb == Compound::Rationals) {
            return Ok(Some(false));
        }
        if ka == Compound::Rationals {
            if matches!(kb, Compound::Reals | Compound::Complexes) {
                return Ok(Some(true));
            }
            if range(kb) {
                return Ok(Some(false));
            }
        }
        if ka == Compound::ImageSet
            && kb == Compound::Reals
            && a.args().len() == 2
            && self.set_is_subset(&a.args()[1], b)? == Some(true)
        {
            let lambda = &a.args()[0];
            let (_, expr) = self.lambda_parts(lambda)?;
            let variables = self.lambda_variables(lambda)?;
            if crate::ext::polys::polys().rational_polynomial(self, &expr, &variables) {
                return Ok(Some(true));
            }
        }
        if ka == Compound::ProductSet && kb == Compound::ProductSet {
            if a.args().len() != b.args().len() {
                return Ok(Some(false));
            }
            let mut answer = Some(true);
            for (left, right) in a.args().iter().zip(b.args()) {
                answer = fuzzy_and([answer, self.set_is_subset(left, right)?]);
                if answer == Some(false) {
                    break;
                }
            }
            return Ok(answer);
        }
        if ka == Compound::ProductSet && is_finiteset(b) {
            let els = self.set_elements(a)?;
            return lazy_and(&els, |x| Ok(fuzzy_bool(&self.set_contains(b, x)?)));
        }
        Ok(None)
    }
    fn interval_subset_union(&self, ia: &super::Iv, b: &Expr) -> Result<Option<bool>> {
        if !b.args().iter().all(|s| is_interval(s) || is_finiteset(s)) {
            return Ok(None);
        }
        let intervals: Vec<super::Iv> = b
            .args()
            .iter()
            .filter(|s| is_interval(s))
            .map(|s| self.iv(s).unwrap())
            .collect();
        let mut all = true;
        for s in &intervals {
            if fuzzy_bool(&self.relational(Compound::StrictLessThan, &ia.start, &s.start)?)
                != Some(true)
            {
                all = false;
                break;
            }
        }
        if all {
            return Ok(Some(false));
        }
        let mut all = true;
        for s in &intervals {
            if fuzzy_bool(&self.relational(Compound::StrictGreaterThan, &ia.end, &s.end)?)
                != Some(true)
            {
                all = false;
                break;
            }
        }
        if all {
            return Ok(Some(false));
        }
        let m = self.sub_(&ia.end, &ia.start);
        if facts(&m).nonzero() == Some(true) {
            let mut all = true;
            for s in &intervals {
                let x = fuzzy_bool(&self.relational(Compound::LessThan, &s.end, &ia.start)?);
                let y = fuzzy_bool(&self.relational(Compound::GreaterThan, &s.start, &ia.end)?);
                if fuzzy_or([x, y]) != Some(true) {
                    all = false;
                    break;
                }
            }
            if all {
                return Ok(Some(false));
            }
        }
        Ok(None)
    }
}
