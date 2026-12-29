//! Set properties: `is_empty`, `is_finite_set`, `inf`, `sup`, `measure`,
//! `boundary`, `closure`, `interior`, `is_open`, `is_closed` and
//! `as_relational`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Iv, fuzzy_bool, is_interval, lazy_and, lazy_or, set_kind};
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::set_node::{host_fact, host_member};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PropsContext {
    /// `s.is_empty`.
    fn sets_set_is_empty(&self, s: &Expr) -> Result<Option<bool>>;
    /// `s.is_finite_set`.
    fn set_is_finite_set(&self, s: &Expr) -> Result<Option<bool>>;
    /// `s.inf`.
    fn sets_set_inf(&self, s: &Expr) -> Result<Expr>;
    /// `s.sup`.
    fn sets_set_sup(&self, s: &Expr) -> Result<Expr>;
    /// `s.measure`.
    fn set_measure(&self, s: &Expr) -> Result<Expr>;
    /// Whether measure arithmetic stays in Python's literal integer zeros.
    /// FiniteSet/EmptySet supply builtin 0; interval lengths supply Exprs.
    fn set_measure_is_literal_zero(&self, s: &Expr) -> bool;
    /// `s.boundary`.
    fn sets_set_boundary(&self, s: &Expr) -> Result<Expr>;
    /// `s.closure`: `s + s.boundary`.
    fn set_closure(&self, s: &Expr) -> Result<Expr>;
    /// `s.interior`: `s - s.boundary`.
    fn sets_set_interior(&self, s: &Expr) -> Result<Expr>;
    /// `s.is_open`.
    fn set_is_open(&self, s: &Expr) -> Result<Option<bool>>;
    /// `s.is_closed`.
    fn set_is_closed(&self, s: &Expr) -> Result<Option<bool>>;
    /// `s.as_relational(x)`.
    fn set_as_relational(&self, s: &Expr, x: &Expr) -> Result<Expr>;
    /// Validate the relational variable shape without evaluating child views.
    /// Runtime-aware callers can then invoke actual user overrides in order.
    fn validate_product_set_relational_symbols(&self, s: &Expr, xs: &[Expr]) -> Result<()>;
    /// `ProductSet.as_relational(*symbols)`.
    fn product_set_as_relational(&self, s: &Expr, xs: &[Expr]) -> Result<Expr>;
    /// The elements of an iterable set, in SymPy's iteration order
    /// (`FiniteSet`, finite `Range`, `ProductSet` and `Union` of those).
    fn sets_set_elements(&self, s: &Expr) -> Result<Vec<Expr>>;
}

/// A property that the host class of `s` defines itself.
fn host_value(s: &Expr, names: &[&'static str]) -> Option<Result<Expr>> {
    Some(host_member(s, names, &[])?.and_then(|value| {
        value.ok_or_else(|| {
            Error::NotImplemented(format!("({}).{}", crate::display::to_str(s), names[0]))
        })
    }))
}

impl PropsContext for crate::Context {
    fn sets_set_is_empty(&self, s: &Expr) -> Result<Option<bool>> {
        crate::install();
        let Some(k) = set_kind(s) else {
            return Err(Error::Type(format!("{s} is not a Set")));
        };
        if let Some(known) = host_fact(s, &["is_empty"], &[]) {
            return known;
        }
        Ok(match k {
            Compound::EmptySet => Some(true),
            Compound::Ext(h) if h.family == crate::ext::families::NATIVE_NUMBER_SETS => Some(false),
            Compound::MatrixSet => Some(false),
            Compound::Interval | Compound::Reals => {
                let iv = self.iv(s).unwrap();
                let k = if iv.lo || iv.ro {
                    Compound::GreaterThan
                } else {
                    Compound::StrictGreaterThan
                };
                fuzzy_bool(&self.relational(k, &iv.start, &iv.end)?)
            }
            Compound::Union | Compound::DisjointUnion => {
                lazy_and(s.args(), |a| self.set_is_empty(a))?
            }
            Compound::ProductSet => lazy_or(s.args(), |a| self.set_is_empty(a))?,
            Compound::Range => match self.range_size(s) {
                Ok(n) => facts(&n).zero(),
                Err(Error::InvalidArgument(_)) => None,
                Err(e) => return Err(e),
            },
            Compound::Intersection
            | Compound::Complement
            | Compound::SymmetricDifference
            | Compound::Set
            | Compound::ConditionSet
            | Compound::ImageSet
            | Compound::CartesianComplexRegion
            | Compound::PolarComplexRegion
            | Compound::PowerSet
            | Compound::Ext(_) => None,
            _ => Some(false),
        })
    }
    fn set_is_finite_set(&self, s: &Expr) -> Result<Option<bool>> {
        crate::install();
        let Some(k) = set_kind(s) else {
            return Err(Error::Type(format!("{s} is not a Set")));
        };
        if let Some(known) = host_fact(s, &["is_finite_set"], &[]) {
            return known;
        }
        Ok(match k {
            Compound::EmptySet | Compound::FiniteSet => Some(true),
            Compound::Ext(h) if h.family == crate::ext::families::NATIVE_NUMBER_SETS => Some(false),
            Compound::Interval | Compound::Reals => facts(&self.set_measure(s)?).zero(),
            Compound::Union => lazy_and(s.args(), |a| self.set_is_finite_set(a))?,
            Compound::Intersection => {
                if lazy_or(s.args(), |a| self.set_is_finite_set(a))? == Some(true) {
                    Some(true)
                } else {
                    None
                }
            }
            Compound::Complement => {
                let a = self.set_is_finite_set(&s.args()[0])?;
                if a == Some(true) {
                    Some(true)
                } else if a == Some(false) && self.set_is_finite_set(&s.args()[1])? == Some(true) {
                    Some(false)
                } else {
                    None
                }
            }
            Compound::DisjointUnion => {
                let all = lazy_and(s.args(), |a| self.set_is_finite_set(a))?;
                crate::assume::fuzzy_or([self.set_is_empty(s)?, all])
            }
            Compound::ProductSet => {
                let all = lazy_and(s.args(), |a| self.set_is_finite_set(a))?;
                crate::assume::fuzzy_or([self.set_is_empty(s)?, all])
            }
            Compound::Range => {
                let a = s.args();
                if facts(&a[0]).integer() == Some(true) && facts(&a[1]).integer() == Some(true) {
                    Some(true)
                } else {
                    facts(&self.range_size(s)?).finite()
                }
            }
            Compound::SymmetricDifference
            | Compound::Set
            | Compound::ConditionSet
            | Compound::ImageSet
            | Compound::CartesianComplexRegion
            | Compound::PolarComplexRegion
            | Compound::PowerSet
            | Compound::Ext(_) => None,
            _ => Some(false),
        })
    }
    fn sets_set_inf(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        self.set_bound(s, true)
    }
    fn sets_set_sup(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        self.set_bound(s, false)
    }
    fn set_measure(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        let Some(k) = set_kind(s) else {
            return Err(Error::Type(format!("{s} is not a Set")));
        };
        if let Some(measure) = host_value(s, &["measure", "_measure"]) {
            return measure;
        }
        match k {
            Compound::Interval | Compound::Reals => {
                let iv = self.iv(s).unwrap();
                // `end - start` with Python arithmetic, as `Interval._measure`;
                // zero where symbolic ends may come in the wrong order.
                let length = self.op_sub(&iv.end, &iv.start);
                if length.as_number().is_some()
                    || facts(&length).extended_nonnegative() == Some(true)
                {
                    return Ok(length);
                }
                Ok(self.func_(Func::Max, vec![self.zero(), length]))
            }
            Compound::FiniteSet | Compound::EmptySet => Ok(self.zero()),
            // ComplexRegion._measure: ProductSet(Reals, Reals).measure
            Compound::UniversalSet | Compound::Complexes => Ok(self.oo()),
            Compound::ProductSet => {
                let mut m = self.one();
                for a in s.args() {
                    m = self.mul([m, self.set_measure(a)?])?;
                }
                Ok(m)
            }
            Compound::Union => self.union_measure(s),
            Compound::CartesianComplexRegion | Compound::PolarComplexRegion => {
                self.set_measure(&s.args()[0])
            }
            _ => Err(Error::NotImplemented(format!(
                "({})._measure",
                crate::display::to_str(s)
            ))),
        }
    }
    fn set_measure_is_literal_zero(&self, s: &Expr) -> bool {
        crate::install();
        match set_kind(s) {
            Some(Compound::FiniteSet | Compound::EmptySet) => true,
            Some(Compound::Union | Compound::ProductSet) => {
                s.args().iter().all(|a| self.set_measure_is_literal_zero(a))
            }
            Some(Compound::CartesianComplexRegion | Compound::PolarComplexRegion) => {
                self.set_measure_is_literal_zero(&s.args()[0])
            }
            _ => false,
        }
    }
    fn sets_set_boundary(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        let Some(k) = set_kind(s) else {
            return Err(Error::Type(format!("{s} is not a Set")));
        };
        if let Some(boundary) = host_value(s, &["boundary", "_boundary"]) {
            return boundary;
        }
        match k {
            Compound::Interval | Compound::Reals => {
                let iv = self.iv(s).unwrap();
                let mut pts = vec![];
                for p in [iv.start, iv.end] {
                    let a = self.func(Func::Abs, std::slice::from_ref(&p))?;
                    if !super::is_oo(&a) {
                        pts.push(p);
                    }
                }
                self.finite_set(pts, true)
            }
            Compound::FiniteSet
            | Compound::EmptySet
            | Compound::Naturals
            | Compound::Naturals0
            | Compound::Integers
            | Compound::Range => Ok(s.clone()),
            Compound::UniversalSet => Ok(self.empty_set()),
            Compound::Rationals => Ok(self.reals()),
            Compound::Union => {
                let args = s.args();
                let mut parts = vec![];
                for i in 0..args.len() {
                    let mut b = self.set_boundary(&args[i])?;
                    for (j, a) in args.iter().enumerate() {
                        if j != i {
                            let int = self.set_interior(a)?;
                            b = self.set_complement(&b, &int, true)?;
                        }
                    }
                    parts.push(b);
                }
                self.set_union(parts, true)
            }
            Compound::ProductSet => {
                let sets = s.args();
                let mut parts = vec![];
                for i in 0..sets.len() {
                    let mut ps = vec![];
                    for (j, b) in sets.iter().enumerate() {
                        let bb = self.set_boundary(b)?;
                        ps.push(if i != j { self.union2(b, &bb)? } else { bb });
                    }
                    parts.push(self.product_set(ps)?);
                }
                self.set_union(parts, true)
            }
            _ => Err(Error::NotImplemented(String::new())),
        }
    }
    fn set_closure(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        let b = self.set_boundary(s)?;
        self.union2(s, &b)
    }
    fn sets_set_interior(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        let b = self.set_boundary(s)?;
        self.set_complement(s, &b, true)
    }
    fn set_is_open(&self, s: &Expr) -> Result<Option<bool>> {
        crate::install();
        let b = self.set_boundary(s)?;
        let i = self.intersect2(s, &b)?;
        self.set_is_empty(&i)
    }
    fn set_is_closed(&self, s: &Expr) -> Result<Option<bool>> {
        crate::install();
        let b = self.set_boundary(s)?;
        self.set_is_subset(&b, s)
    }
    fn set_as_relational(&self, s: &Expr, x: &Expr) -> Result<Expr> {
        crate::install();
        let Some(k) = set_kind(s) else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'as_relational'",
                crate::order::class_name(s)
            )));
        };
        match k {
            Compound::Interval | Compound::Reals => {
                self.interval_relational(&self.iv(s).unwrap(), x)
            }
            Compound::EmptySet => Ok(self.boolean(false)),
            Compound::UniversalSet => Ok(self.boolean(true)),
            Compound::FiniteSet => {
                let v = self
                    .elements(s)
                    .iter()
                    .map(|e| self.rel(Compound::Equality, x, e))
                    .collect::<Result<Vec<_>>>()?;
                self.and_or(false, v)
            }
            Compound::Union => {
                let a = s.args();
                if a.len() == 2 && a.iter().all(is_interval) {
                    let (p, q) = (self.iv(&a[0]).unwrap(), self.iv(&a[1]).unwrap());
                    if p.end == q.start && p.ro && q.lo {
                        let mincond = if p.lo {
                            self.rel(Compound::StrictGreaterThan, x, &p.start)?
                        } else {
                            self.rel(Compound::GreaterThan, x, &p.start)?
                        };
                        let maxcond = if q.ro {
                            self.rel(Compound::StrictLessThan, x, &q.end)?
                        } else {
                            self.rel(Compound::LessThan, x, &q.end)?
                        };
                        let necond = self.rel(Compound::Unequality, x, &p.end)?;
                        return self.and_or(true, vec![necond, mincond, maxcond]);
                    }
                }
                let v = a
                    .iter()
                    .map(|i| self.set_as_relational(i, x))
                    .collect::<Result<Vec<_>>>()?;
                self.and_or(false, v)
            }
            Compound::Intersection => {
                let v = s
                    .args()
                    .iter()
                    .map(|i| self.set_as_relational(i, x))
                    .collect::<Result<Vec<_>>>()?;
                self.and_or(true, v)
            }
            Compound::Complement => {
                let a = self.set_as_relational(&s.args()[0], x)?;
                let b = self.set_as_relational(&s.args()[1], x)?;
                let nb = self.not(&b)?;
                self.and_or(true, vec![a, nb])
            }
            Compound::SymmetricDifference => {
                let a = self.set_as_relational(&s.args()[0], x)?;
                let b = self.set_as_relational(&s.args()[1], x)?;
                self.xor(vec![a, b])
            }
            Compound::Naturals | Compound::Naturals0 | Compound::Integers => {
                let fl = self.func(Func::Floor, std::slice::from_ref(x))?;
                let eq = self.rel(Compound::Equality, &fl, x)?;
                let lo = if k == Compound::Integers {
                    self.rel(Compound::StrictLessThan, &self.neg_oo(), x)?
                } else {
                    self.rel(Compound::GreaterThan, x, &self.set_inf(s)?)?
                };
                let hi = self.rel(Compound::StrictLessThan, x, &self.oo())?;
                self.and_or(true, vec![eq, lo, hi])
            }
            Compound::Range => self.range_as_relational(s, x),
            Compound::ConditionSet => self.condition_set_relational(s, x),
            Compound::ProductSet => Err(Error::InvalidArgument(
                "number of symbols must match the number of sets".into(),
            )),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'as_relational'",
                crate::order::class_name(s)
            ))),
        }
    }
    fn validate_product_set_relational_symbols(&self, s: &Expr, xs: &[Expr]) -> Result<()> {
        crate::install();
        if xs.len() != s.args().len() || !xs.iter().all(|x| matches!(x.node(), Node::Symbol(_))) {
            return Err(Error::InvalidArgument(
                "number of symbols must match the number of sets".into(),
            ));
        }
        Ok(())
    }
    fn product_set_as_relational(&self, s: &Expr, xs: &[Expr]) -> Result<Expr> {
        crate::install();
        self.validate_product_set_relational_symbols(s, xs)?;
        let v = s
            .args()
            .iter()
            .zip(xs)
            .map(|(s, x)| self.set_as_relational(s, x))
            .collect::<Result<Vec<_>>>()?;
        self.and_or(true, v)
    }
    fn sets_set_elements(&self, s: &Expr) -> Result<Vec<Expr>> {
        crate::install();
        match set_kind(s) {
            Some(Compound::EmptySet) => Ok(vec![]),
            Some(Compound::FiniteSet) => Ok(self.elements(s).to_vec()),
            Some(Compound::Range) => self.range_elements(s),
            Some(Compound::ProductSet) => {
                let mut acc: Vec<Vec<Expr>> = vec![vec![]];
                for a in s.args() {
                    let es = self.set_elements(a)?;
                    let mut next = vec![];
                    for p in &acc {
                        for e in &es {
                            let mut q = p.clone();
                            q.push(e.clone());
                            next.push(q);
                        }
                    }
                    acc = next;
                }
                acc.into_iter().map(|t| self.tuple(&t)).collect()
            }
            Some(Compound::Union) => {
                // roundrobin(*(iter(arg) for arg in args))
                let lists = s
                    .args()
                    .iter()
                    .map(|a| self.set_elements(a))
                    .collect::<Result<Vec<_>>>()?;
                let mut out = vec![];
                let n = lists.iter().map(Vec::len).max().unwrap_or(0);
                for i in 0..n {
                    for l in &lists {
                        if let Some(e) = l.get(i) {
                            out.push(e.clone());
                        }
                    }
                }
                Ok(out)
            }
            Some(Compound::Intersection) => self.intersection_elements(s),
            // The elements of a set defined in Python, unless they may not end.
            Some(Compound::Set)
                if self.set_is_finite_set(s)? == Some(true)
                    && let Some(elements) = host_value(s, &["__iter__"]) =>
            {
                Ok(elements?.args().to_vec())
            }
            // Python's iter() of a set without __iter__.
            Some(
                k @ (Compound::Interval
                | Compound::Reals
                | Compound::UniversalSet
                | Compound::Complexes
                | Compound::Set),
            ) => Err(Error::Type(format!(
                "'{}' object is not iterable",
                if k == Compound::Set {
                    crate::order::class_name(s)
                } else {
                    k.name()
                }
            ))),
            Some(k) => Err(Error::Unsupported(format!("iterating over {}", k.name()))),
            None => Err(Error::Type(format!("{s} is not a Set"))),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PropsContextInternal {
    fn set_bound(&self, s: &Expr, inf: bool) -> Result<Expr>;
    /// `Union._measure`: inclusion-exclusion over the intersections.
    fn union_measure(&self, s: &Expr) -> Result<Expr>;
    fn rel(&self, k: Compound, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Interval.as_relational(x)`.
    fn interval_relational(&self, iv: &Iv, x: &Expr) -> Result<Expr>;
    /// `iter(Intersection(...))` over its finite sets: the elements of the
    /// smallest one decidedly in all the others. `TypeError` when every
    /// candidate has an element whose membership is undecided.
    fn intersection_elements(&self, s: &Expr) -> Result<Vec<Expr>>;
}

impl PropsContextInternal for crate::Context {
    fn set_bound(&self, s: &Expr, inf: bool) -> Result<Expr> {
        let Some(k) = set_kind(s) else {
            return Err(Error::Type(format!("{s} is not a Set")));
        };
        let names: &[&'static str] = if inf {
            &["inf", "_inf"]
        } else {
            &["sup", "_sup"]
        };
        if let Some(bound) = host_value(s, names) {
            return bound;
        }
        let mm = if inf { Func::Min } else { Func::Max };
        match k {
            Compound::Interval | Compound::Reals => {
                let iv = self.iv(s).unwrap();
                Ok(if inf { iv.start } else { iv.end })
            }
            Compound::FiniteSet => self.func(mm, self.elements(s)),
            Compound::Union => {
                let v = s
                    .args()
                    .iter()
                    .map(|a| self.set_bound(a, inf))
                    .collect::<Result<Vec<_>>>()?;
                self.func(mm, &v)
            }
            Compound::Naturals if inf => Ok(self.one()),
            Compound::Naturals0 if inf => Ok(self.zero()),
            Compound::Naturals | Compound::Naturals0 => Ok(self.oo()),
            Compound::Integers | Compound::Rationals => {
                Ok(if inf { self.neg_oo() } else { self.oo() })
            }
            Compound::Range => self.range_bound(s, inf),
            Compound::Intersection => Err(Error::NotImplemented(String::new())),
            _ => Err(Error::NotImplemented(format!(
                "({})._{}",
                crate::display::to_str(s),
                if inf { "inf" } else { "sup" }
            ))),
        }
    }
    fn union_measure(&self, s: &Expr) -> Result<Expr> {
        let args = crate::order::sympy_args(s);
        // Upstream tracks each intersection with a FiniteSet of sets, not
        // integer indices. Membership includes symbolic set equality and
        // can raise when it does not decide to a bool.
        let mut sets = args
            .iter()
            .map(|a| Ok((self.finite_set(vec![a.clone()], true)?, a.clone())))
            .collect::<Result<Vec<(Expr, Expr)>>>()?;
        let mut measure = self.zero();
        let mut parity = 1i64;
        while !sets.is_empty() {
            let mut total = self.zero();
            for (_, inter) in &sets {
                total = self.add([total, self.set_measure(inter)?])?;
            }
            measure = self.add([measure, self.mul([self.int(parity), total])?])?;
            let mut next = vec![];
            for (sos, inter) in &sets {
                for newset in &args {
                    // One that may equal another counts as different.
                    if super::fuzzy_bool(&self.set_contains(sos, newset)?) == Some(true) {
                        continue;
                    }
                    let singleton = self.finite_set(vec![newset.clone()], true)?;
                    let combined = self.union2(sos, &singleton)?;
                    let intersection = self.intersect2(newset, inter)?;
                    // Source filters a generator: measure this intersection
                    // before requesting the next membership/intersection.
                    // Eager generation changes which exception is observed.
                    if !self.set_measure(&intersection)?.is_zero() {
                        next.push((combined, intersection));
                    }
                }
            }
            let mut unique: Vec<(Expr, Expr)> = vec![];
            for (sos, inter) in next {
                if !unique.iter().any(|(old, _)| *old == sos) {
                    unique.push((sos, inter));
                }
            }
            sets = unique;
            parity = -parity;
        }
        Ok(measure)
    }
    fn rel(&self, k: Compound, a: &Expr, b: &Expr) -> Result<Expr> {
        self.py_rel(k, a, b)
    }
    fn interval_relational(&self, iv: &Iv, x: &Expr) -> Result<Expr> {
        let right = if iv.ro {
            self.rel(Compound::StrictLessThan, x, &iv.end)?
        } else {
            self.rel(Compound::LessThan, x, &iv.end)?
        };
        let left = if iv.lo {
            self.rel(Compound::StrictLessThan, &iv.start, x)?
        } else {
            self.rel(Compound::LessThan, &iv.start, x)?
        };
        self.and_or(true, vec![left, right])
    }
    fn intersection_elements(&self, s: &Expr) -> Result<Vec<Expr>> {
        let mut candidates: Vec<&Expr> = s
            .args()
            .iter()
            .filter(|a| matches!(set_kind(a), Some(Compound::FiniteSet | Compound::EmptySet)))
            .collect();
        if candidates.is_empty() {
            return Err(Error::Type(
                "None of the constituent sets are iterable".into(),
            ));
        }
        candidates.sort_by_key(|a| self.elements(a).len());
        for c in candidates {
            let rest: Vec<Expr> = s.args().iter().filter(|a| *a != c).cloned().collect();
            let other = self.set_intersection(rest, false)?;
            let mut out = vec![];
            let mut completed = true;
            for x in self.elements(c) {
                match self.set_in(&other, x) {
                    Ok(true) => out.push(x.clone()),
                    Ok(false) => {}
                    Err(Error::Type(_) | Error::RelationalTruth(_)) => completed = false,
                    Err(e) => return Err(e),
                }
            }
            if completed {
                return Ok(out);
            }
        }
        Err(Error::Type(
            "The computation had not completed because of the undecidable set membership is found in every candidates."
                .into(),
        ))
    }
}
