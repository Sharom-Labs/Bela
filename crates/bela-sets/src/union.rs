//! The `union_sets` dispatch (`sympy/sets/handlers/union.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{is_finiteset, is_interval, is_true, set_kind};
use crate::build::compare::is_comparable;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnionContextInternal {
    /// `union_sets(a, b)`: the union as one or more sets, or `None` when
    /// no rule applies.
    fn union_sets(&self, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>>;
    /// `union_sets(Interval, Interval)`.
    fn union_interval_interval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `Interval._is_comparable(other)`.
    fn intervals_comparable(&self, a: &super::Iv, b: &super::Iv) -> bool;
    /// `union_sets(Interval, Set)`.
    fn union_interval_set(&self, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>>;
}

impl UnionContextInternal for crate::Context {
    fn union_sets(&self, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>> {
        crate::install();
        use Compound as K;
        let (ka, kb) = (set_kind(a).unwrap(), set_kind(b).unwrap());
        let one = |e: &Expr| Ok(Some(vec![e.clone()]));
        // The most specific registrations first.
        match (ka, kb) {
            (K::Naturals0, K::Naturals | K::Naturals0)
            | (K::Rationals, K::Naturals | K::Naturals0)
            | (K::Reals, K::Naturals | K::Naturals0 | K::Rationals) => return one(a),
            _ => {}
        }
        match ka {
            K::Ext(h) if let Some(r) = crate::ext::family(h.family).union_sets(self, a, b) => {
                return r;
            }
            K::Integers => {
                let i = self.intersect2(a, b)?;
                if self.set_eq(&i, a) {
                    return one(b);
                } else if self.set_eq(&i, b) {
                    return one(a);
                }
                return Ok(None);
            }
            K::Complexes => {
                // ComplexRegion: a subset of the reals is absorbed.
                if self.set_is_subset(b, &self.reals())? == Some(true) {
                    return one(a);
                }
                return Ok(None);
            }
            K::CartesianComplexRegion | K::PolarComplexRegion => {
                return Ok(self.complex_region_union(a, b)?.map(|r| vec![r]));
            }
            K::EmptySet => return one(b),
            K::UniversalSet => return one(a),
            K::ProductSet => {
                if self.set_is_subset(b, a)? == Some(true) {
                    return one(a);
                }
                if kb != K::ProductSet {
                    return Ok(None);
                }
                let (sa, sb) = (a.args(), b.args());
                if sa.len() != sb.len() {
                    return Ok(None);
                }
                if sa.len() == 2 {
                    if self.set_eq(&sa[0], &sb[0]) {
                        let u = self.union2(&sa[1], &sb[1])?;
                        return self
                            .product_set(vec![sa[0].clone(), u])
                            .map(|p| Some(vec![p]));
                    }
                    if self.set_eq(&sa[1], &sb[1]) {
                        let u = self.union2(&sa[0], &sb[0])?;
                        return self
                            .product_set(vec![u, sa[1].clone()])
                            .map(|p| Some(vec![p]));
                    }
                }
                return Ok(None);
            }
            K::Interval | K::Reals => {
                if is_interval(b) {
                    return self
                        .union_interval_interval(a, b)
                        .map(|r| r.map(|x| vec![x]));
                }
                if kb == K::UniversalSet {
                    return one(b);
                }
                return self.union_interval_set(a, b);
            }
            K::FiniteSet => {
                if is_finiteset(b) {
                    let mut all = self.elements(a).to_vec();
                    all.extend(self.elements(b).iter().cloned());
                    return self.finite_set(all, true).map(|f| Some(vec![f]));
                }
                let mut first_absorbed = None;
                for (i, x) in self.elements(a).iter().enumerate() {
                    if super::is_true(&self.set_contains(b, x)?) {
                        first_absorbed = Some(i);
                        break;
                    }
                }
                if let Some(i) = first_absorbed {
                    // The prefix was already checked and not absorbed; the
                    // element at i was absorbed. Do not repeat those possibly
                    // expensive symbolic/numerical membership decisions.
                    let mut keep = self.elements(a)[..i].to_vec();
                    for x in &self.elements(a)[i + 1..] {
                        if !super::is_true(&self.set_contains(b, x)?) {
                            keep.push(x.clone());
                        }
                    }
                    let f = self.finite_set(keep, true)?;
                    return Ok(Some(vec![f, b.clone()]));
                }
                return Ok(None);
            }
            _ => {}
        }
        Ok(None)
    }
    fn union_interval_interval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let (ia, ib) = (self.iv(a).unwrap(), self.iv(b).unwrap());
        if !self.intervals_comparable(&ia, &ib) {
            return Ok(None);
        }
        let end = self.func(Func::Min, &[ia.end.clone(), ib.end.clone()])?;
        let start = self.func(Func::Max, &[ia.start.clone(), ib.start.clone()])?;
        let lt = super::fuzzy_bool(&self.relational(Compound::StrictLessThan, &end, &start)?);
        let lt = match lt {
            Some(v) => v,
            None => {
                return Err(Error::Type(
                    "cannot determine truth value of Relational".into(),
                ));
            }
        };
        if lt {
            return Ok(None);
        }
        // The same number may be written in two forms.
        let same = |x: &Expr, y: &Expr| -> Result<Option<bool>> {
            if x == y {
                return Ok(Some(true));
            }
            // An infinite end is written in one form only.
            if [x, y].iter().any(|e| {
                matches!(
                    e.node(),
                    crate::Node::Special(
                        crate::Special::Infinity | crate::Special::NegativeInfinity
                    )
                )
            }) {
                return Ok(Some(false));
            }
            if [x, y]
                .iter()
                .any(|e| crate::assume::facts(e).finite() != Some(true))
            {
                return Ok(self.is_eq(x, y));
            }
            self.vanishes(&self.sub(x, y)?)
        };
        if !self.set_in(a, &end)? && !self.set_in(b, &end)? && same(&end, &start)? != Some(false) {
            return Ok(None);
        }
        let start = self.func(Func::Min, &[ia.start.clone(), ib.start.clone()])?;
        let end = self.func(Func::Max, &[ia.end.clone(), ib.end.clone()])?;
        // An end is open if neither interval that begins or ends there has it.
        let is_open = |bound: &Expr, sides: [(&Expr, bool); 2]| -> Result<Option<bool>> {
            if sides[0].1 == sides[1].1 {
                return Ok(Some(sides[0].1));
            }
            let mut open = Some(true);
            for (side, side_open) in sides {
                if side_open {
                    continue;
                }
                match same(side, bound)? {
                    Some(true) => return Ok(Some(false)),
                    Some(false) => {}
                    None => open = None,
                }
            }
            Ok(open)
        };
        let lo = is_open(&start, [(&ia.start, ia.lo), (&ib.start, ib.lo)])?;
        let ro = is_open(&end, [(&ia.end, ia.ro), (&ib.end, ib.ro)])?;
        let (Some(lo), Some(ro)) = (lo, ro) else {
            return Ok(None);
        };
        self.interval(&start, &end, lo, ro).map(Some)
    }
    fn intervals_comparable(&self, a: &super::Iv, b: &super::Iv) -> bool {
        crate::install();
        [&a.start, &a.end, &b.start, &b.end]
            .into_iter()
            .all(is_comparable)
    }
    fn union_interval_set(&self, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>> {
        let ia = self.iv(a).unwrap();
        let fin = |e: &Expr| crate::assume::facts(e).finite() == Some(true);
        let left = ia.lo && is_true(&self.set_contains(b, &ia.start)?) && fin(&ia.start);
        let right = ia.ro && is_true(&self.set_contains(b, &ia.end)?) && fin(&ia.end);
        if left || right {
            // Close only the endpoints with proved membership. An unknown
            // endpoint remains represented by the other set in the union.
            let new_a = self.interval(&ia.start, &ia.end, ia.lo && !left, ia.ro && !right)?;
            return Ok(Some(vec![new_a, b.clone()]));
        }
        Ok(None)
    }
}
