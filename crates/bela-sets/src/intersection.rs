//! The `intersection_sets` dispatch (`sympy/sets/handlers/intersection.py`)
//! and `Intersection._handle_finite_sets`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{fuzzy_bool, is_finiteset_flag, is_interval, is_neg_oo, is_oo, lazy_and, set_kind};
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use std::cmp::Ordering::{self, Equal, Greater, Less};

/// `e.has(Float)`.
fn has_float(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Number(crate::number::Number::Float(_))))
}

fn endpoint_order(c: &crate::Context, a: &Expr, b: &Expr) -> Option<Ordering> {
    if a == b {
        return Some(Equal);
    }
    let finite_real = |e: &Expr| facts(e).real() == Some(true);
    if is_neg_oo(a) || is_oo(a) {
        if is_neg_oo(b) || is_oo(b) || finite_real(b) {
            return Some(if is_neg_oo(a) { Less } else { Greater });
        }
        return None;
    }
    if is_neg_oo(b) || is_oo(b) {
        return finite_real(a).then(|| if is_oo(b) { Less } else { Greater });
    }
    if !finite_real(a) || !finite_real(b) {
        return None;
    }
    // Only subtract finite reals: a common, potentially infinite offset
    // cannot be cancelled to decide a strict order.
    let diff = c.sub_(a, b);
    let f = facts(&diff);
    if f.zero() == Some(true) {
        Some(Equal)
    } else if f.negative() == Some(true) {
        Some(Less)
    } else if f.positive() == Some(true) {
        Some(Greater)
    } else {
        None
    }
}

pub(crate) fn intersect_symbolic_intervals(
    c: &crate::Context,
    a: &Expr,
    b: &Expr,
) -> Result<Option<Expr>> {
    let (Some(a), Some(b)) = (c.iv(a), c.iv(b)) else {
        return Ok(None);
    };
    if c.intervals_comparable(&a, &b) {
        return Ok(None);
    }
    let order = |l: &Expr, r: &Expr| endpoint_order(c, l, r);
    let disjoint = |end: &Expr, ro, start: &Expr, lo| match order(end, start) {
        Some(Less) => true,
        Some(Equal) => ro || lo,
        _ => false,
    };
    if disjoint(&a.end, a.ro, &b.start, b.lo) || disjoint(&b.end, b.ro, &a.start, a.lo) {
        return Ok(Some(c.empty_set()));
    }
    let tied = |a: &Expr, b: &Expr| {
        let mut endpoints = [a.clone(), b.clone()];
        crate::order::ordered(&mut endpoints);
        endpoints[0].clone()
    };
    let (start, lo) = match order(&a.start, &b.start) {
        Some(Less) => (b.start.clone(), b.lo),
        Some(Greater) => (a.start.clone(), a.lo),
        Some(Equal) => (tied(&a.start, &b.start), a.lo || b.lo),
        None => return Ok(None),
    };
    let (end, ro) = match order(&a.end, &b.end) {
        Some(Less) => (a.end.clone(), a.ro),
        Some(Greater) => (b.end.clone(), b.ro),
        Some(Equal) => (tied(&a.end, &b.end), a.ro || b.ro),
        None => return Ok(None),
    };
    match order(&start, &end) {
        Some(Less) => c.interval(&start, &end, lo, ro).map(Some),
        Some(Equal) if !lo && !ro => c.finite_set(vec![end], true).map(Some),
        Some(Equal | Greater) => Ok(Some(c.empty_set())),
        None => Ok(None),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntersectionContext {
    /// `Intersection._handle_finite_sets(args)`.
    fn intersection_finite_sets(&self, args: &[Expr]) -> Result<Option<Expr>>;
}

impl IntersectionContext for crate::Context {
    fn intersection_finite_sets(&self, args: &[Expr]) -> Result<Option<Expr>> {
        crate::install();
        let (fs_args, others): (Vec<Expr>, Vec<Expr>) =
            args.iter().cloned().partition(is_finiteset_flag);
        if fs_args.is_empty() {
            return Ok(None);
        }
        let mut fs_sets: Vec<Vec<Expr>> = fs_args
            .iter()
            .map(|f| {
                // Source uses set(fs), not FiniteSet's ordered args. Numeric
                // hash collisions can reverse equal-valued Float forms here.
                crate::python_hash::expr_set_order(self.dedupe(self.elements(f).to_vec()))
            })
            .collect();
        let union_of = |sets: &[Vec<Expr>]| -> Vec<Expr> {
            self.dedupe(sets.iter().flatten().cloned().collect())
        };
        let mut definite: Vec<Expr> = vec![];
        let add_def = |definite: &mut Vec<Expr>, e: &Expr| {
            if !definite.iter().any(|d| self.hash_eq(d, e)) {
                definite.push(e.clone());
            }
        };
        for e in union_of(&fs_sets) {
            let inall = self.contains_all(args, &e)?;
            if inall == Some(true) {
                add_def(&mut definite, &e);
            }
            if inall.is_some() {
                for s in fs_sets.iter_mut() {
                    s.retain(|x| !self.hash_eq(x, &e));
                }
            }
        }
        let mut fs_elements = union_of(&fs_sets);
        let mut fs_symsets = fs_sets
            .iter()
            .map(|s| self.finite_set(s.clone(), true))
            .collect::<Result<Vec<_>>>()?;
        while !fs_elements.is_empty() {
            let mut removed = false;
            for idx in 0..fs_elements.len() {
                let e = fs_elements[idx].clone();
                let infs = self.contains_all(&fs_symsets, &e)?;
                if infs == Some(true) {
                    add_def(&mut definite, &e);
                }
                if infs.is_some() {
                    for (n, s) in fs_sets.iter_mut().enumerate() {
                        if s.iter().any(|x| self.hash_eq(x, &e)) {
                            s.retain(|x| !self.hash_eq(x, &e));
                            fs_symsets[n] = self.finite_set(s.clone(), true)?;
                        }
                    }
                    fs_elements.remove(idx);
                    removed = true;
                    break;
                }
            }
            if !removed {
                break;
            }
        }
        if fs_sets.iter().any(Vec::is_empty) {
            fs_sets = vec![vec![]];
        }
        if !definite.is_empty() {
            for fs in fs_sets.iter_mut() {
                for d in &definite {
                    if !fs.iter().any(|x| self.hash_eq(x, d)) {
                        fs.push(d.clone());
                    }
                }
            }
        }
        if fs_sets.len() == 1 && fs_sets[0].is_empty() {
            return Ok(Some(self.empty_set()));
        }
        let mut sets = fs_sets
            .iter()
            .map(|s| self.finite_set(s.clone(), true))
            .collect::<Result<Vec<_>>>()?;
        let all_elements = union_of(&fs_sets);
        let mut rest_sets = vec![];
        for o in others {
            let mut redundant = true;
            for e in &all_elements {
                if fuzzy_bool(&self.set_contains(&o, e)?) != Some(true) {
                    redundant = false;
                    break;
                }
            }
            if !redundant {
                rest_sets.push(o);
            }
        }
        if !rest_sets.is_empty() {
            let rest = self.set_intersection(rest_sets, true)?;
            if set_kind(&rest) == Some(Compound::EmptySet) {
                return Ok(Some(self.empty_set()));
            }
            if set_kind(&rest) == Some(Compound::Intersection) {
                sets.extend(rest.args().iter().cloned());
            } else {
                sets.push(rest);
            }
        }
        if sets.len() == 1 {
            return Ok(sets.pop());
        }
        self.set_intersection(sets, false).map(Some)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntersectionContextInternal {
    fn contains_all(&self, sets: &[Expr], e: &Expr) -> Result<Option<bool>>;
    /// `intersection_sets(a, b)`, or `None` when no rule applies.
    fn intersection_sets(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `_intlike_interval(a, b)`.
    fn intlike_interval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `intersection_sets(Interval, Interval)`.
    fn intersect_intervals(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// For native intersection and continuous support restriction. Keep the
    /// compatibility constructor's numeric-endpoint policy separate.
    fn intersect_with_endpoint_assumptions(&self, args: Vec<Expr>) -> Result<Expr>;
}

impl IntersectionContextInternal for crate::Context {
    fn intersect_with_endpoint_assumptions(&self, args: Vec<Expr>) -> Result<Expr> {
        crate::evaluated_intersection(self, args, true)
    }
    fn contains_all(&self, sets: &[Expr], e: &Expr) -> Result<Option<bool>> {
        lazy_and(sets, |s| Ok(fuzzy_bool(&self.set_contains(s, e)?)))
    }
    fn intersection_sets(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        crate::install();
        use Compound as K;
        let (ka, kb) = (set_kind(a).unwrap(), set_kind(b).unwrap());
        let nat = |k: K| matches!(k, K::Naturals | K::Naturals0);
        match (ka, kb) {
            (K::Ext(h), _)
                if let Some(r) = crate::ext::family(h.family).intersection_sets(self, a, b) =>
            {
                return r;
            }
            _ if nat(ka) && kb == K::Integers => return Ok(Some(a.clone())),
            _ if nat(ka) && nat(kb) => {
                return Ok(Some(if ka == K::Naturals {
                    a.clone()
                } else {
                    b.clone()
                }));
            }
            (K::Interval | K::Reals, _) if nat(kb) => return self.intersection_sets(b, a),
            (K::Integers, K::Reals) => return Ok(Some(a.clone())),
            (K::Range, K::Interval | K::Reals) => return self.range_intersect_interval(a, b),
            (K::Range, _) if nat(kb) => {
                let iv = self.interval(&self.set_inf(b)?, &self.oo(), false, false)?;
                return self.intersection_sets(a, &iv);
            }
            (K::Range, K::Range) => return self.range_intersect_range(a, b),
            (K::Range, K::Integers | K::Rationals) => return Ok(Some(a.clone())),
            (K::Interval | K::Reals, K::Interval | K::Reals) => {
                return self.intersect_intervals(a, b);
            }
            (K::CartesianComplexRegion | K::PolarComplexRegion, _) => {
                return self.complex_region_intersect(a, b);
            }
            (K::ImageSet, _) => return self.imageset_intersect(a, b),
            (K::ConditionSet, K::ConditionSet) => return Ok(None),
            (K::ConditionSet, _) => {
                let a_ = a.args();
                let base = self.intersect2(&a_[2], b)?;
                return self.condition_set(&a_[0], &a_[1], &base).map(Some);
            }
            (K::EmptySet, _) => return Ok(Some(self.empty_set())),
            (K::UniversalSet, _) => return Ok(Some(b.clone())),
            (K::ProductSet, K::ProductSet) => {
                if a.args().len() != b.args().len() {
                    return Ok(Some(self.empty_set()));
                }
                let sets = a
                    .args()
                    .iter()
                    .zip(b.args())
                    .map(|(i, j)| self.intersect2(i, j))
                    .collect::<Result<Vec<_>>>()?;
                return self.product_set(sets).map(Some);
            }
            (K::FiniteSet, K::FiniteSet) => {
                let bs = self.elements(b);
                let both: Vec<Expr> = self
                    .elements(a)
                    .iter()
                    .filter(|e| bs.iter().any(|x| self.hash_eq(x, e)))
                    .cloned()
                    .collect();
                return self.finite_set(both, true).map(Some);
            }
            (K::FiniteSet, _) => {
                let mut keep = vec![];
                for el in self.elements(a) {
                    match self.set_in(b, el) {
                        Ok(true) => keep.push(el.clone()),
                        Ok(false) => {}
                        Err(Error::Type(_) | Error::RelationalTruth(_)) => return Ok(None),
                        Err(e) => return Err(e),
                    }
                }
                return self.finite_set(keep, true).map(Some);
            }
            (K::Integers | K::Naturals | K::Naturals0, K::Rationals) | (K::Rationals, K::Reals) => {
                return Ok(Some(a.clone()));
            }
            (K::Integers, K::Interval) => return self.intlike_interval(a, b),
            _ if nat(ka) && is_interval(b) => return self.intlike_interval(a, b),
            (K::Complexes, _) => {
                if self.set_is_subset(b, &self.reals())? == Some(true) {
                    return self.intersect2(&self.reals(), b).map(Some);
                }
                return Ok(None);
            }
            _ => {}
        }
        Ok(None)
    }
    fn intlike_interval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let ib = self.iv(b).unwrap();
        if super::is_neg_oo(&ib.start) && super::is_oo(&ib.end) {
            return Ok(Some(a.clone()));
        }
        let attempt = || -> Result<Option<Expr>> {
            let c = self.func(Func::Ceiling, std::slice::from_ref(&ib.start))?;
            let start = self.py_max(&self.set_inf(a)?, &c)?;
            let f = self.func(Func::Floor, std::slice::from_ref(&ib.end))?;
            let stop = self.add([f, self.one()])?;
            let s = self.range_new(&[start, stop, self.one()])?;
            self.intersection_sets(&s, b)
        };
        match attempt() {
            // The ends of the interval are not known to be before or after
            // those of the integers.
            Err(Error::InvalidArgument(_) | Error::Type(_) | Error::RelationalTruth(_)) => Ok(None),
            r => r,
        }
    }
    fn intersect_intervals(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        if self.is_reals(a) {
            return Ok(Some(b.clone()));
        }
        let (ia, ib) = (self.iv(a).unwrap(), self.iv(b).unwrap());
        if !self.intervals_comparable(&ia, &ib) {
            return Ok(None);
        }
        let le = |x: &Expr, y: &Expr| self.rel_truth(&self.relational(Compound::LessThan, x, y)?);
        let lt = |x: &Expr, y: &Expr| {
            self.rel_truth(&self.relational(Compound::StrictLessThan, x, y)?)
        };
        let gt = |x: &Expr, y: &Expr| {
            self.rel_truth(&self.relational(Compound::StrictGreaterThan, x, y)?)
        };
        if !(le(&ia.start, &ib.end)? && le(&ib.start, &ia.end)?) {
            return Ok(Some(self.empty_set()));
        }
        let first = || -> Expr {
            let mut v = vec![a.clone(), b.clone()];
            crate::order::ordered(&mut v);
            v.swap_remove(0)
        };
        let (start, lo) = if lt(&ia.start, &ib.start)? {
            (ib.start.clone(), ib.lo)
        } else if gt(&ia.start, &ib.start)? {
            (ia.start.clone(), ia.lo)
        } else {
            let mut start = ia.start.clone();
            if ia.start != ib.start {
                if has_float(&ib.start) && !has_float(&ia.start) {
                    start = ib.start.clone();
                } else if has_float(&ia.start) && !has_float(&ib.start) {
                    start = ia.start.clone();
                } else {
                    start = self.iv(&first()).unwrap().start;
                }
            }
            (start, ia.lo || ib.lo)
        };
        let (end, ro) = if lt(&ia.end, &ib.end)? {
            (ia.end.clone(), ia.ro)
        } else if gt(&ia.end, &ib.end)? {
            (ib.end.clone(), ib.ro)
        } else {
            let mut end = ia.end.clone();
            if ia.end != ib.end {
                if has_float(&ib.end) && !has_float(&ia.end) {
                    end = ib.end.clone();
                } else if has_float(&ia.end) && !has_float(&ib.end) {
                    end = ia.end.clone();
                } else {
                    end = self.iv(&first()).unwrap().end;
                }
            }
            (end, ia.ro || ib.ro)
        };
        // `end - start == 0` with Python arithmetic: a zero difference of
        // numbers is the integer 0 (`Float._new`), unlike `Add`'s `0.0`.
        if self.op_sub(&end, &start).is_zero() && (lo || ro) {
            return Ok(Some(self.empty_set()));
        }
        self.interval(&start, &end, lo, ro).map(Some)
    }
}
