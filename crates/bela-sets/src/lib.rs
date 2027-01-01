//! Sets: SymPy's `sympy.sets` (`Interval`, `FiniteSet`, `Union`,
//! `Intersection`, `Complement`, `SymmetricDifference`, `ProductSet`,
//! `Range`, the singleton sets and `Contains`).
//!
//! Ported from SymPy 1.14 (`sympy/sets/sets.py`, `fancysets.py`,
//! `contains.py` and the dispatch handlers in `sympy/sets/handlers/`).
//! Each set is a [`Compound`] node whose arguments are in SymPy's order.
//!
//! Errors follow SymPy: [`Error::NotImplemented`] is SymPy's own
//! `NotImplementedError` (which ported code catches where SymPy does),
//! [`Error::InvalidArgument`] its `ValueError` and [`Error::Type`] its
//! `TypeError`. [`Error::Unsupported`] marks a case bela hasn't ported.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

mod as_set;
mod attained;
mod by_name;
pub mod calculus;
pub use by_name::set_class;
pub mod condition;
mod contains;
mod disjoint;
pub mod fancysets;
mod finite_order;
pub mod inequalities;
mod install;
mod intersection;
pub use install::install;
mod iter;
mod matrix;
pub mod native;
pub mod native_image;
pub mod native_numbers;
pub mod ordinals;
mod pairwise_hash;
pub mod powerset;
pub mod primes;
mod props;
pub mod pyset;
mod range;
mod range_slice;
mod range_witness;
pub use range_slice::{RangeSlice, slice_indices};
pub mod setexpr;
pub mod slim_t1;
mod solve;
mod subset;
pub mod undefined;
mod union;

#[cfg(test)]
mod kernel_hooks;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};

/// A pairwise simplification rule: the replacement of two arguments, or
/// `None` when they don't combine.
type PairRule<'a> = dyn Fn(&Expr, &Expr) -> Result<Option<Vec<Expr>>> + 'a;

pub use crate::build::set_support::fuzzy_bool;
pub use crate::set_node::{
    Iv, is_false, is_finiteset, is_finiteset_flag, is_interval, is_kind, is_neg_oo, is_oo, is_set,
    is_true, set_kind,
};

/// SymPy's `fuzzy_and` over a generator: the values are computed in turn,
/// stopping at the first `False` (so later ones may not be computed at
/// all, nor raise).
pub(crate) fn lazy_and<T>(
    items: impl IntoIterator<Item = T>,
    mut f: impl FnMut(T) -> Result<Option<bool>>,
) -> Result<Option<bool>> {
    let mut rv = Some(true);
    for it in items {
        match f(it)? {
            Some(false) => return Ok(Some(false)),
            None => rv = None,
            Some(true) => {}
        }
    }
    Ok(rv)
}

/// SymPy's `fuzzy_or` over a generator, stopping at the first `True`.
pub(crate) fn lazy_or<T>(
    items: impl IntoIterator<Item = T>,
    mut f: impl FnMut(T) -> Result<Option<bool>>,
) -> Result<Option<bool>> {
    let r = lazy_and(items, |t| Ok(f(t)?.map(|b| !b)))?;
    Ok(r.map(|b| !b))
}

/// A value of `Set._infimum_key`, ordered as SymPy compares them.
#[derive(Clone, Debug)]
enum InfKey {
    NegInf,
    Num(bela_mp::Mpf),
    PosInf,
}

impl InfKey {
    fn rank(&self) -> u8 {
        match self {
            InfKey::NegInf => 0,
            InfKey::Num(_) => 1,
            InfKey::PosInf => 2,
        }
    }

    fn cmp(&self, o: &InfKey) -> Ordering {
        match (self, o) {
            (InfKey::Num(a), InfKey::Num(b)) => bela_mp::mpf::mpf_cmp(a, b).cmp(&0),
            _ => self.rank().cmp(&o.rank()),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootContext {
    /// `Interval(start, end, left_open, right_open)`, the flags given as
    /// SymPy expressions (`true` or `false`).
    fn interval_new(&self, start: &Expr, end: &Expr, lo: &Expr, ro: &Expr) -> Result<Expr>;
    /// `Interval.__new__`.
    fn sets_interval(&self, start: &Expr, end: &Expr, lo: bool, ro: bool) -> Result<Expr>;
    /// `FiniteSet(*args, evaluate=evaluate)`.
    fn sets_finite_set(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr>;
    /// `Union(*args, evaluate=evaluate)`.
    fn sets_set_union(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr>;
    fn sets_union2(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Intersection(*args, evaluate=evaluate)`.
    fn sets_set_intersection(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr>;
    fn sets_intersect2(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Complement(a, b, evaluate=evaluate)`.
    fn sets_set_complement(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr>;
    /// `SymmetricDifference(a, b, evaluate=evaluate)`.
    fn set_symmetric_difference(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr>;
    /// `ProductSet(*sets)`.
    fn product_set(&self, sets: Vec<Expr>) -> Result<Expr>;
    /// `Contains(x, s, evaluate=evaluate)`.
    fn contains_new(&self, x: &Expr, s: &Expr, evaluate: bool) -> Result<Expr>;
    /// A set node rebuilt with new arguments, evaluated as its class does
    /// (`self.func(*args)`).
    fn sets_set_rebuild(&self, k: Compound, args: Vec<Expr>) -> Result<Expr>;
}

fn evaluated_intersection(
    c: &Context,
    args: Vec<Expr>,
    endpoint_assumptions: bool,
) -> Result<Expr> {
    crate::install();
    c.check_all(&args)?;
    let mut args = c.dedupe(args);
    crate::order::ordered(&mut args);
    let mut flat = vec![];
    for a in args {
        match a.node() {
            Node::Compound(Compound::Intersection, xs) => flat.extend(xs.iter().cloned()),
            _ => flat.push(a),
        }
    }
    c.simplify_intersection(flat, endpoint_assumptions)
}

impl RootContext for crate::Context {
    fn interval_new(&self, start: &Expr, end: &Expr, lo: &Expr, ro: &Expr) -> Result<Expr> {
        crate::install();
        self.check_all([start, end, lo, ro])?;
        let flag = |e: &Expr| {
            if is_true(e) {
                Some(true)
            } else if is_false(e) {
                Some(false)
            } else {
                None
            }
        };
        let (Some(l), Some(r)) = (flag(lo), flag(ro)) else {
            return Err(Error::NotImplemented(format!(
                "left_open and right_open can have only true/false values, got {lo} and {ro}"
            )));
        };
        self.interval(start, end, l, r)
    }
    fn sets_interval(&self, start: &Expr, end: &Expr, lo: bool, ro: bool) -> Result<Expr> {
        crate::install();
        self.check_all([start, end])?;
        if !(crate::build::logic::is_expr(start) && crate::build::logic::is_expr(end)) {
            // _sympify succeeds, but `is_extended_real` doesn't exist.
            return Err(Error::Unsupported(
                "Interval with non-Expr endpoints".into(),
            ));
        }
        let diff = self.sub_(end, start);
        let real = crate::assume::fuzzy_and([start, end, &diff].map(|i| facts(i).extended_real()));
        if real == Some(false) {
            return Err(Error::InvalidArgument(
                "Non-real intervals are not supported".into(),
            ));
        }
        if self.is_lt(end, start) == Some(true) || facts(&diff).negative() == Some(true) {
            return Ok(self.empty_set());
        }
        if end == start {
            if lo || ro {
                return Ok(self.empty_set());
            }
            if is_oo(start) || is_neg_oo(start) {
                return Ok(self.empty_set());
            }
            return self.finite_set(vec![end.clone()], true);
        }
        let lo = lo || is_neg_oo(start);
        let ro = ro || is_oo(end);
        if is_oo(start) || is_neg_oo(end) {
            return Ok(self.empty_set());
        }
        Ok(self.set_raw(
            Compound::Interval,
            vec![
                start.clone(),
                end.clone(),
                self.boolean(lo),
                self.boolean(ro),
            ],
        ))
    }
    fn sets_finite_set(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        crate::install();
        self.check_all(&args)?;
        if evaluate && args.is_empty() {
            return Ok(self.empty_set());
        }
        // The canonical-key dictionary keeps the first form in ordered
        // traversal, not the first form supplied by the caller.
        let mut args = args;
        crate::order::ordered(&mut args);
        let mut uniq: Vec<Expr> = Vec::with_capacity(args.len());
        for a in args {
            if !uniq.iter().any(|u| self.hash_eq(u, &a)) {
                uniq.push(a);
            }
        }
        // SymPy's `ordered(args)` compares the sort keys of two numbers by
        // value, which raises for `nan` against another number with its node
        // count (a Float counts 0.5, so it never meets `nan` there).
        if finite_set_has_nan_order_conflict(uniq.iter()) {
            return Err(Error::Type("Invalid NaN comparison".into()));
        }
        // Elements equal up to their bound symbols are one (SymPy keys
        // them by `as_dummy()`, keeping the first in canonical order).
        let bound = |e: &Expr| {
            crate::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .any(|n| {
                    matches!(
                        n.node(),
                        Node::Compound(Compound::Lambda | Compound::ConditionSet, _)
                    )
                })
        };
        if uniq.len() > 1 && uniq.iter().any(bound) {
            let mut ord = uniq.clone();
            crate::order::ordered(&mut ord);
            let mut keyed: Vec<(Expr, Expr)> = vec![];
            for i in ord.into_iter().rev() {
                let k = if matches!(i.node(), Node::Symbol(_)) {
                    i.clone()
                } else {
                    self.as_dummy(&i)?
                };
                match keyed.iter_mut().find(|(kk, _)| *kk == k) {
                    Some(e) => e.1 = i,
                    None => keyed.push((k, i)),
                }
            }
            uniq = keyed.into_iter().map(|(_, v)| v).collect();
        } else {
            // Canonical-key insertion runs in reversed ordered traversal,
            // followed by a Python set round-trip. This matters for numeric
            // hash collisions whose default sort keys are unordered.
            uniq = finite_order::numeric_round_trip(uniq);
        }
        let uniq = self.ordered_by_infimum(uniq)?;
        Ok(self.set_raw(Compound::FiniteSet, uniq))
    }
    fn sets_set_union(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        crate::install();
        self.check_all(&args)?;
        if evaluate {
            let mut flat = vec![];
            for a in args {
                match a.node() {
                    Node::Compound(Compound::Union, xs) => flat.extend(xs.iter().cloned()),
                    _ => flat.push(a),
                }
            }
            return self.simplify_union(flat);
        }
        let args = self.ordered_by_infimum(args)?;
        Ok(self.set_raw(Compound::Union, args))
    }
    fn sets_union2(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        crate::install();
        self.set_union(vec![a.clone(), b.clone()], true)
    }
    fn sets_set_intersection(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        if evaluate {
            return evaluated_intersection(self, args, false);
        }
        crate::install();
        self.check_all(&args)?;
        let mut args = self.dedupe(args);
        crate::order::ordered(&mut args);
        let args = self.ordered_by_infimum(args)?;
        Ok(self.set_raw(Compound::Intersection, args))
    }
    fn sets_intersect2(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        crate::install();
        self.set_intersection(vec![a.clone(), b.clone()], true)
    }
    fn sets_set_complement(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr> {
        crate::install();
        crate::recursion::nested(|| self.set_complement_guarded(a, b, evaluate))?
    }
    fn set_symmetric_difference(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr> {
        crate::install();
        crate::recursion::nested(|| self.set_symmetric_difference_guarded(a, b, evaluate))?
    }
    fn product_set(&self, sets: Vec<Expr>) -> Result<Expr> {
        crate::install();
        self.check_all(&sets)?;
        if !sets.iter().all(is_set) {
            return Err(Error::Type(
                "Arguments to ProductSet should be of type Set".into(),
            ));
        }
        if sets.is_empty() {
            let t = self.tuple(&[])?;
            return self.finite_set(vec![t], true);
        }
        if sets.iter().any(|s| is_kind(s, Compound::EmptySet)) {
            return Ok(self.empty_set());
        }
        Ok(self.set_raw(Compound::ProductSet, sets))
    }
    fn contains_new(&self, x: &Expr, s: &Expr, evaluate: bool) -> Result<Expr> {
        crate::install();
        self.check_all([x, s])?;
        if !is_set(s) {
            return Err(Error::Type(format!(
                "expecting Set, not {}",
                crate::order::class_name(s)
            )));
        }
        if evaluate {
            if let Some(r) = self.set_contains_raw(s, x)? {
                if is_true(&r) || is_false(&r) {
                    return Ok(r);
                }
            }
        }
        Ok(self.set_raw(Compound::Contains, vec![x.clone(), s.clone()]))
    }
    fn sets_set_rebuild(&self, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        crate::install();
        match k {
            k if k.is_singleton_set() => Ok(self.set_singleton(k)),
            Compound::Interval => self.interval_new(&args[0], &args[1], &args[2], &args[3]),
            Compound::MatrixSet => self.matrix_set(&args[0], &args[1], &args[2]),
            Compound::FiniteSet => self.finite_set(args, true),
            Compound::Union => self.set_union(args, true),
            Compound::Intersection => self.set_intersection(args, true),
            Compound::Complement => self.set_complement(&args[0], &args[1], true),
            Compound::SymmetricDifference => {
                self.set_symmetric_difference(&args[0], &args[1], true)
            }
            Compound::ProductSet => self.product_set(args),
            Compound::Range => self.range_new(&args),
            Compound::Contains => self.contains_new(&args[0], &args[1], true),
            Compound::ConditionSet => self.condition_set(&args[0], &args[1], &args[2]),
            Compound::ImageSet => self.imageset_new(&args[0], args[1..].to_vec()),
            Compound::CartesianComplexRegion => self.cartesian_complex_region(&args[0]),
            Compound::PolarComplexRegion => self.polar_complex_region(&args[0]),
            _ => Ok(self.set_raw(k, args)),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootContextInternal {
    fn require_sets(&self, args: &[Expr], msg: &str) -> Result<()>;
    /// `Set._infimum_key(e)`: the infimum evaluated as a float, or `oo` when
    /// it isn't known or comparable.
    fn infimum_key(&self, e: &Expr) -> Result<InfKey>;
    /// `ordered(args, Set._infimum_key)`: by infimum, then by node count
    /// and sort key.
    fn ordered_by_infimum(&self, args: Vec<Expr>) -> Result<Vec<Expr>>;
    /// `simplify_union(args)`.
    fn simplify_union(&self, args: Vec<Expr>) -> Result<Expr>;
    /// The arguments of the pairwise loops of `simplify_union` and
    /// `simplify_intersection`, distinct. SymPy visits them in the order of
    /// a Python `set`, which depends on hashes; bela tries the absorbing
    /// singletons first, then keeps the order given.
    fn dedupe_ranked(&self, args: Vec<Expr>) -> Vec<Expr>;
    /// The pair-wise rules of `simplify_union` and `simplify_intersection`:
    /// while some pair `(s, t)` has a rule, replace the two by its result.
    ///
    /// SymPy tries the pairs in the order of a Python `set`, which depends
    /// on hashes, so a rule that raises (a membership or comparison that
    /// doesn't decide) may or may not be reached. Known host hashes follow
    /// that traversal and stop at its first exception. Without a Python
    /// host (or for unsupported hashes), retain the ranked/deferred path.
    fn pairwise(&self, args: Vec<Expr>, rule: &PairRule<'_>) -> Result<Vec<Expr>>;
    /// Distinct elements, as a Python `set` keeps them.
    fn dedupe(&self, args: Vec<Expr>) -> Vec<Expr>;
    /// `simplify_intersection(args)`.
    fn simplify_intersection(&self, args: Vec<Expr>, endpoint_assumptions: bool) -> Result<Expr>;
    fn set_complement_guarded(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr>;
    /// `s._complement(other)`: `other - s`, or `None`.
    fn complement_of(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// `Set._complement(self, other)`.
    fn complement_base(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// Python's `list.sort()` of comparable numbers.
    fn sort_numbers(&self, v: &mut [Expr]) -> Result<()>;
    fn set_symmetric_difference_guarded(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr>;
}

impl RootContextInternal for crate::Context {
    fn require_sets(&self, args: &[Expr], msg: &str) -> Result<()> {
        if args.iter().all(is_set) {
            Ok(())
        } else {
            Err(Error::Type(msg.into()))
        }
    }
    fn infimum_key(&self, e: &Expr) -> Result<InfKey> {
        if !is_set(e) {
            return Ok(InfKey::PosInf);
        }
        let inf = match self.set_inf(e) {
            Ok(i) => i,
            Err(Error::NotImplemented(_) | Error::InvalidArgument(_)) => return Ok(InfKey::PosInf),
            Err(e) => return Err(e),
        };
        if !crate::build::compare::is_comparable(&inf) {
            return Ok(InfKey::PosInf);
        }
        let v = self
            .evalf(&inf, 15, &crate::build::evalf::EvalfOptions::default())
            .map_err(|_| Error::Unsupported(format!("evalf of the infimum {inf}")))?;
        Ok(match v.node() {
            Node::Special(Special::Infinity) => InfKey::PosInf,
            Node::Special(Special::NegativeInfinity) => InfKey::NegInf,
            Node::Number(crate::number::Number::Float(f)) => InfKey::Num(f.mpf().clone()),
            Node::Number(n) => {
                InfKey::Num(crate::build::num::Coeff::Num(n.clone()).as_mpf_op(53).0)
            }
            _ => return Err(Error::Unsupported(format!("infimum key of {e}"))),
        })
    }
    fn ordered_by_infimum(&self, args: Vec<Expr>) -> Result<Vec<Expr>> {
        crate::install();
        let mut keyed: Vec<(InfKey, Expr)> = Vec::with_capacity(args.len());
        for a in args {
            keyed.push((self.infimum_key(&a)?, a));
        }
        // Group by key (stable), sort the groups by key, then order within
        // each group.
        let mut groups: Vec<(InfKey, Vec<Expr>)> = vec![];
        for (k, a) in keyed {
            match groups
                .iter_mut()
                .find(|(g, _)| g.cmp(&k) == Ordering::Equal)
            {
                Some((_, v)) => v.push(a),
                None => groups.push((k, vec![a])),
            }
        }
        groups.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out = vec![];
        for (_, mut v) in groups {
            if v.len() > 1 {
                crate::order::ordered(&mut v);
            }
            out.extend(v);
        }
        Ok(out)
    }
    fn simplify_union(&self, args: Vec<Expr>) -> Result<Expr> {
        if args.is_empty() {
            return Ok(self.empty_set());
        }
        self.require_sets(&args, "Input args to Union must be Sets")?;
        let mut args = args;
        let nfinite = args.iter().filter(|x| is_finiteset_flag(x)).count();
        if nfinite > 1 {
            let elems: Vec<Expr> = args
                .iter()
                .filter(|x| is_finiteset_flag(x))
                .flat_map(|x| self.elements(x).to_vec())
                .collect();
            let fs = self.finite_set(elems, true)?;
            let mut rest: Vec<Expr> = args.into_iter().filter(|x| !is_finiteset_flag(x)).collect();
            rest.insert(0, fs);
            args = rest;
        }
        let args = self.dedupe(args);
        let mut args = self.pairwise(args, &|a, b| self.union_sets(a, b))?;
        if args.len() == 1 {
            return Ok(args.pop().unwrap());
        }
        self.set_union(args, false)
    }
    fn dedupe_ranked(&self, args: Vec<Expr>) -> Vec<Expr> {
        let mut args = self.dedupe(args);
        let rank = |e: &Expr| match set_kind(e) {
            Some(Compound::UniversalSet | Compound::EmptySet) => 0,
            Some(Compound::Complexes) => 1,
            Some(Compound::Reals) => 2,
            Some(Compound::Integers | Compound::Rationals) => 3,
            Some(Compound::Naturals0 | Compound::Naturals) => 4,
            _ => 5,
        };
        args.sort_by_key(rank);
        args
    }
    fn pairwise(&self, mut args: Vec<Expr>, rule: &PairRule<'_>) -> Result<Vec<Expr>> {
        if let Some(result) = self.pairwise_hash(args.clone(), rule)? {
            return Ok(result);
        }
        args = self.dedupe_ranked(args);
        'outer: loop {
            let mut deferred = None;
            for i in 0..args.len() {
                for j in 0..args.len() {
                    if i == j {
                        continue;
                    }
                    let new = match rule(&args[i], &args[j]) {
                        Ok(Some(new)) => new,
                        Ok(None) => continue,
                        Err(e @ (Error::Type(_) | Error::RelationalTruth(_))) => {
                            deferred.get_or_insert(e);
                            continue;
                        }
                        Err(e) => return Err(e),
                    };
                    let mut next: Vec<Expr> = args
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| *k != i && *k != j)
                        .map(|(_, x)| x.clone())
                        .collect();
                    next.extend(new);
                    args = self.dedupe_ranked(next);
                    continue 'outer;
                }
            }
            if let Some(e) = deferred {
                return Err(e);
            }
            return Ok(args);
        }
    }
    fn dedupe(&self, args: Vec<Expr>) -> Vec<Expr> {
        crate::install();
        let mut out: Vec<Expr> = Vec::with_capacity(args.len());
        for a in args {
            if !out.iter().any(|u| self.hash_eq(u, &a)) {
                out.push(a);
            }
        }
        out
    }
    fn simplify_intersection(
        &self,
        mut args: Vec<Expr>,
        endpoint_assumptions: bool,
    ) -> Result<Expr> {
        if args.is_empty() {
            return Ok(self.universal_set());
        }
        self.require_sets(&args, "Input args to Union must be Sets")?;
        if args.iter().any(|a| is_kind(a, Compound::EmptySet)) {
            return Ok(self.empty_set());
        }
        if let Some(rv) = self.intersection_finite_sets(&args)? {
            return Ok(rv);
        }
        if let Some(i) = args.iter().position(|s| is_kind(s, Compound::Union)) {
            let s = args[i].clone();
            let others: Vec<Expr> = self.dedupe(
                args.iter()
                    .filter(|a| !self.hash_eq(a, &s))
                    .cloned()
                    .collect(),
            );
            if !others.is_empty() {
                let other = evaluated_intersection(self, others, endpoint_assumptions)?;
                let parts = s
                    .args()
                    .iter()
                    .map(|a| {
                        evaluated_intersection(
                            self,
                            vec![a.clone(), other.clone()],
                            endpoint_assumptions,
                        )
                    })
                    .collect::<Result<Vec<_>>>()?;
                return self.set_union(parts, true);
            }
            return self.set_union(s.args().to_vec(), true);
        }
        if let Some(i) = args.iter().position(|s| is_kind(s, Compound::Complement)) {
            let s = args.remove(i);
            let mut others = args;
            others.push(s.args()[0].clone());
            let inter = evaluated_intersection(self, others, endpoint_assumptions)?;
            return self.set_complement(&inter, &s.args()[1], true);
        }
        let args = self.dedupe(args);
        let mut args = self.pairwise(args, &|a, b| {
            if endpoint_assumptions
                && let Some(r) = intersection::intersect_symbolic_intervals(self, a, b)?
            {
                return Ok(Some(vec![r]));
            }
            Ok(self.intersection_sets(a, b)?.map(|r| vec![r]))
        })?;
        if args.len() == 1 {
            return Ok(args.pop().unwrap());
        }
        self.set_intersection(args, false)
    }
    fn set_complement_guarded(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr> {
        self.check_all([a, b])?;
        if !evaluate {
            return Ok(self.set_raw(Compound::Complement, vec![a.clone(), b.clone()]));
        }
        // Complement.reduce: `B == S.UniversalSet or A.is_subset(B)`, where
        // a non-set A has no `is_subset` and `is_subset` rejects a non-set B.
        if is_kind(b, Compound::UniversalSet) {
            return Ok(self.empty_set());
        }
        if !is_set(a) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_subset'",
                crate::order::class_name(a)
            )));
        }
        if !is_set(b) {
            return Err(Error::InvalidArgument(format!(
                "Unknown argument '{}'",
                crate::display::to_str(b)
            )));
        }
        if self.set_is_subset(a, b)? == Some(true) {
            return Ok(self.empty_set());
        }
        if is_kind(b, Compound::Union) {
            let parts = b
                .args()
                .iter()
                .map(|s| self.set_complement(a, s, true))
                .collect::<Result<Vec<_>>>()?;
            return self.set_intersection(parts, true);
        }
        match self.complement_of(b, a)? {
            Some(r) => Ok(r),
            None => Ok(self.set_raw(Compound::Complement, vec![a.clone(), b.clone()])),
        }
    }
    fn complement_of(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        match set_kind(s) {
            Some(Compound::EmptySet) => return Ok(Some(other.clone())),
            Some(Compound::UniversalSet) => return Ok(Some(self.empty_set())),
            Some(Compound::Interval | Compound::Reals) => {
                if self.is_reals(other) {
                    let iv = self.iv(s).expect("interval");
                    let a = self.interval(&self.neg_oo(), &iv.start, true, !iv.lo)?;
                    let b = self.interval(&iv.end, &self.oo(), !iv.ro, true)?;
                    return self.union2(&a, &b).map(Some);
                }
                if is_finiteset(other) {
                    let nums = self.elements(other).iter().any(crate::assume::is_number);
                    if !nums {
                        return Ok(None);
                    }
                }
            }
            Some(Compound::FiniteSet) => {
                if is_interval(other) {
                    let (mut nums, mut syms) = (vec![], vec![]);
                    for m in self.elements(s) {
                        if crate::assume::is_number(m) && facts(m).real() == Some(true) {
                            nums.push(m.clone());
                        } else if facts(m).real() == Some(false) {
                        } else {
                            syms.push(m.clone());
                        }
                    }
                    if self.is_reals(other) && !nums.is_empty() {
                        self.sort_numbers(&mut nums)?;
                        let mut ivs = vec![self.interval(&self.neg_oo(), &nums[0], true, true)?];
                        for w in nums.windows(2) {
                            ivs.push(self.interval(&w[0], &w[1], true, true)?);
                        }
                        ivs.push(self.interval(nums.last().unwrap(), &self.oo(), true, true)?);
                        let u = self.set_union(ivs, false)?;
                        if !syms.is_empty() {
                            let f = self.finite_set(syms, true)?;
                            return Ok(Some(self.set_complement(&u, &f, false)?));
                        }
                        return Ok(Some(u));
                    } else if nums.is_empty() {
                        if !syms.is_empty() {
                            let f = self.finite_set(syms, true)?;
                            return Ok(Some(self.set_complement(other, &f, false)?));
                        }
                        return Ok(Some(other.clone()));
                    }
                } else if is_finiteset(other) {
                    // Decide membership against the *original* subtrahend.
                    // A removed subtrahend member can still alias another
                    // symbolic candidate after specialization (e.g. y=1 in
                    // {1,y} minus {y}). Keep it in every undecided test.
                    let (mut definite, mut pending) = (vec![], vec![]);
                    for candidate in self.elements(other) {
                        match fuzzy_bool(&self.set_contains(s, candidate)?) {
                            Some(true) => {}
                            Some(false) => definite.push(candidate.clone()),
                            None => pending.push(candidate.clone()),
                        }
                    }
                    let definite = self.finite_set(definite, true)?;
                    if pending.is_empty() {
                        return Ok(Some(definite));
                    }
                    let pending = self.finite_set(pending, true)?;
                    let held = self.set_complement(&pending, s, false)?;
                    return self.union2(&definite, &held).map(Some);
                }
            }
            _ => {}
        }
        self.complement_base(s, other)
    }
    fn complement_base(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        if is_kind(s, Compound::ProductSet) && is_kind(other, Compound::ProductSet) {
            let (ss, os) = (s.args(), other.args());
            if ss.len() != os.len() {
                return Ok(Some(other.clone()));
            }
            let mut overlaps = vec![];
            for n in 0..ss.len() {
                let mut sets = vec![];
                for (i, (si, oi)) in ss.iter().zip(os).enumerate() {
                    sets.push(if i != n {
                        oi.clone()
                    } else {
                        self.set_complement(oi, si, true)?
                    });
                }
                overlaps.push(self.product_set(sets)?);
            }
            return self.set_union(overlaps, true).map(Some);
        }
        if is_interval(other) {
            if is_interval(s) || is_finiteset(s) {
                let comp = self.set_complement(&self.reals(), s, true)?;
                return self.intersect2(other, &comp).map(Some);
            }
            return Ok(None);
        }
        match set_kind(other) {
            Some(Compound::Union) => {
                let parts = other
                    .args()
                    .iter()
                    .map(|o| self.set_complement(o, s, true))
                    .collect::<Result<Vec<_>>>()?;
                self.set_union(parts, true).map(Some)
            }
            Some(Compound::Complement) => {
                let u = self.union2(&other.args()[1], s)?;
                Ok(Some(self.set_complement(&other.args()[0], &u, false)?))
            }
            Some(Compound::EmptySet) => Ok(Some(self.empty_set())),
            Some(Compound::FiniteSet) => {
                let (mut f, mut none) = (vec![], vec![]);
                for x in self.elements(other) {
                    match fuzzy_bool(&self.set_contains(s, x)?) {
                        Some(false) => f.push(x.clone()),
                        None => none.push(x.clone()),
                        Some(true) => {}
                    }
                }
                let a = self.finite_set(f, true)?;
                let b = if none.is_empty() {
                    self.empty_set()
                } else {
                    let n = self.finite_set(none, true)?;
                    self.set_complement(&n, s, false)?
                };
                self.union2(&a, &b).map(Some)
            }
            _ => Ok(None),
        }
    }
    fn sort_numbers(&self, v: &mut [Expr]) -> Result<()> {
        crate::install();
        let mut err = None;
        v.sort_by(|a, b| {
            if a == b {
                return Ordering::Equal;
            }
            match self.is_lt(a, b) {
                Some(true) => Ordering::Less,
                Some(false) => match self.is_lt(b, a) {
                    Some(true) => Ordering::Greater,
                    Some(false) => Ordering::Equal,
                    None => {
                        err = Some(());
                        Ordering::Equal
                    }
                },
                None => {
                    err = Some(());
                    Ordering::Equal
                }
            }
        });
        if err.is_some() {
            return Err(Error::Type(
                "cannot determine truth value of Relational".into(),
            ));
        }
        Ok(())
    }
    fn set_symmetric_difference_guarded(&self, a: &Expr, b: &Expr, evaluate: bool) -> Result<Expr> {
        self.check_all([a, b])?;
        if !evaluate {
            return Ok(self.set_raw(Compound::SymmetricDifference, vec![a.clone(), b.clone()]));
        }
        // B._symmetric_difference(A): a non-set B has no such method; a
        // non-set A is returned by the empty and universal sets, and
        // rejected by `Complement(B, A)` otherwise.
        if !is_set(b) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute '_symmetric_difference'",
                crate::order::class_name(b)
            )));
        }
        match set_kind(b) {
            Some(Compound::EmptySet | Compound::UniversalSet) => Ok(a.clone()),
            _ => {
                let x = self.set_complement(b, a, true)?;
                let y = self.set_complement(a, b, true)?;
                // Combining the finite pieces is optional. A singleton NaN
                // and an exact number can both survive the differences, but
                // merging them would make FiniteSet try to order NaN by value.
                let parts = [&x, &y].into_iter().flat_map(|set| match set.node() {
                    Node::Compound(Compound::Union, items) => &items[..],
                    _ => std::slice::from_ref(set),
                });
                if finite_set_has_nan_order_conflict(
                    parts
                        .clone()
                        .filter(|set| is_finiteset(set))
                        .flat_map(|set| self.elements(set)),
                ) {
                    return self.set_union(parts.cloned().collect(), false);
                }
                self.union2(&x, &y)
            }
        }
    }
}

fn finite_set_has_nan_order_conflict<'a>(elements: impl Iterator<Item = &'a Expr>) -> bool {
    let (mut nan, mut number) = (false, false);
    for element in elements {
        match element.node() {
            Node::Special(Special::NaN) => nan = true,
            Node::Number(
                crate::number::Number::Integer(_) | crate::number::Number::Rational(_),
            )
            | Node::Special(Special::Infinity | Special::NegativeInfinity) => number = true,
            _ => {}
        }
        if nan && number {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod test_support;
