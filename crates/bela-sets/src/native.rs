//! Mathematical operations shared by the opt-in set adapters.
use crate::prelude::*;
use bela_core::set_node::{is_false, is_set, is_true, set_kind};
use bela_core::{Compound, Context, Error, Expr, Node, Result, Special};

#[derive(Clone, Copy)]
pub enum Operation {
    Union,
    Intersection,
    Difference,
    SymmetricDifference,
    ComplementWithin,
    CartesianProduct,
}

#[derive(Clone, Copy)]
pub enum Predicate {
    Empty,
    Finite,
    Open,
    Closed,
    Subset,
    Superset,
    ProperSubset,
    ProperSuperset,
    Disjoint,
}

const MAX_FACTORS: usize = 4096;

pub fn require_set(c: &Context, value: &Expr) -> Result<()> {
    c.check(value)?;
    if is_set(value) && !value.needs_host() {
        return Ok(());
    }
    Err(Error::Type("expected a MathSet".into()))
}

/// Keep unevaluated membership when there is no decision.
pub fn membership(c: &Context, set: &Expr, element: &Expr) -> Result<Expr> {
    require_set(c, set)?;
    c.check(element)?;
    if let Node::Symbol(symbol) = element.node()
        && symbol
            .declared_domain()
            .is_some_and(|domain| c.set_eq(domain, set))
    {
        return Ok(c.boolean(true));
    }
    if let Some((base, a, b)) = crate::native_image::unary_affine(c, set)
        && bela_core::assume::ask(element, bela_core::assume::Fact::Finite) != Some(false)
    {
        let preimage = c.div(&c.sub(element, &b)?, &a)?;
        return membership(c, &base, &preimage);
    }
    match c.set_contains(set, element) {
        Ok(answer) if is_true(&answer) || is_false(&answer) => Ok(answer),
        Ok(_) | Err(Error::NotImplemented(_) | Error::Unsupported(_)) => {
            c.logic_unevaluated(Compound::Contains, vec![element.clone(), set.clone()])
        }
        Err(e) => Err(e),
    }
}

pub fn membership_bool(c: &Context, set: &Expr, element: &Expr) -> Result<bool> {
    let result = membership(c, set, element)?;
    match result.node() {
        Node::Special(Special::True) => Ok(true),
        Node::Special(Special::False) => Ok(false),
        _ => Err(Error::Type(format!(
            "cannot decide whether {element} is in {set}; use S.contains(x) for a symbolic condition"
        ))),
    }
}

pub(crate) fn flat_factors(sets: &[Expr]) -> Result<Vec<Expr>> {
    let mut work: Vec<&Expr> = sets.iter().rev().collect();
    let mut factors = Vec::new();
    while let Some(s) = work.pop() {
        if factors.len() + work.len() >= MAX_FACTORS {
            return Err(Error::InvalidArgument("too many Cartesian factors".into()));
        }
        if let Node::Compound(Compound::ProductSet, parts) = s.node() {
            work.extend(parts.iter().rev());
        } else {
            factors.push(s.clone());
        }
    }
    Ok(factors)
}

pub fn operation(c: &Context, op: Operation, first: &Expr, others: Vec<Expr>) -> Result<Expr> {
    require_set(c, first)?;
    for other in &others {
        require_set(c, other)?;
    }
    let all = || {
        let mut xs = Vec::with_capacity(others.len() + 1);
        xs.push(first.clone());
        xs.extend(others.iter().cloned());
        xs
    };
    let only = || {
        if let [other] = others.as_slice() {
            Ok(other)
        } else {
            Err(Error::Type("expected exactly one other set".into()))
        }
    };
    match op {
        Operation::Union
        | Operation::Intersection
        | Operation::Difference
        | Operation::CartesianProduct
            if others.is_empty() =>
        {
            Ok(first.clone())
        }
        Operation::Union => c.set_union(all(), true),
        Operation::Intersection => c.intersect_with_endpoint_assumptions(all()),
        Operation::Difference => c.set_complement(first, &c.set_union(others, true)?, true),
        Operation::SymmetricDifference => c.set_symmetric_difference(first, only()?, true),
        Operation::ComplementWithin => c.set_complement(only()?, first, true),
        Operation::CartesianProduct => c.product_set(flat_factors(&all())?),
    }
}

/// Construct a region directly when its angle set is already canonical.
/// The compatibility constructor's normalizer only handles pi multiples.
pub fn complex_region(c: &Context, left: Expr, right: Expr, polar: bool) -> Result<Expr> {
    require_set(c, &left)?;
    require_set(c, &right)?;
    if [&left, &right]
        .into_iter()
        .any(|s| set_kind(s) == Some(Compound::EmptySet))
    {
        return Ok(c.set_singleton(Compound::EmptySet));
    }
    let axes = c.product_set(vec![left, right.clone()])?;
    if polar {
        let two_pi = c.mul([c.integer(2), c.pi()])?;
        let canonical = c.interval(&c.zero(), &two_pi, false, true)?;
        if c.set_is_subset(&right, &canonical)? == Some(true) {
            return Ok(c.set_raw(Compound::PolarComplexRegion, vec![axes]));
        }
    }
    c.complex_region(&axes, polar)
}

pub fn cartesian_power(c: &Context, set: &Expr, order: usize) -> Result<Expr> {
    require_set(c, set)?;
    let factors = flat_factors(std::slice::from_ref(set))?;
    if factors.len().saturating_mul(order) > MAX_FACTORS {
        return Err(Error::InvalidArgument("too many Cartesian factors".into()));
    }
    c.product_set((0..order).flat_map(|_| factors.iter().cloned()).collect())
}

pub fn predicate(
    c: &Context,
    test: Predicate,
    set: &Expr,
    other: Option<&Expr>,
) -> Result<Option<bool>> {
    require_set(c, set)?;
    if let Some(other) = other {
        require_set(c, other)?;
    }
    let other = || other.ok_or_else(|| Error::Type("expected another set".into()));
    let subset = |a: &Expr, b: &Expr| -> Result<Option<bool>> {
        match crate::native_image::lattice_subset(c, a, b) {
            Some(known) => Ok(Some(known)),
            None => c.set_is_subset(a, b),
        }
    };
    let proper = |a, b| {
        let forward = subset(a, b)?;
        let reverse = subset(b, a)?;
        Ok(bela_core::assume::fuzzy_and([
            forward,
            reverse.map(|x| !x),
        ]))
    };
    let result = match test {
        Predicate::Empty => c.set_is_empty(set),
        Predicate::Finite => c.set_is_finite_set(set),
        Predicate::Open => c.set_is_open(set),
        Predicate::Closed => c.set_is_closed(set),
        Predicate::Subset => subset(set, other()?),
        Predicate::Superset => subset(other()?, set),
        Predicate::ProperSubset => proper(set, other()?),
        Predicate::ProperSuperset => proper(other()?, set),
        Predicate::Disjoint => c
            .intersect2(set, other()?)
            .and_then(|intersection| c.set_is_empty(&intersection)),
    };
    match result {
        Err(Error::NotImplemented(_) | Error::Unsupported(_)) => Ok(None),
        result => result,
    }
}

pub fn extremum(c: &Context, set: &Expr, lower: bool, attained: bool) -> Result<Expr> {
    require_set(c, set)?;
    let bound = if set_kind(set) == Some(Compound::EmptySet) {
        c.special(if lower {
            Special::Infinity
        } else {
            Special::NegativeInfinity
        })
    } else if lower {
        c.set_inf(set)?
    } else {
        c.set_sup(set)?
    };
    if !attained {
        return Ok(bound);
    }
    let (extreme, limit) = if lower {
        ("minimum", "infimum")
    } else {
        ("maximum", "supremum")
    };
    let present = membership(c, set, &bound)?;
    if is_true(&present) {
        Ok(bound)
    } else if is_false(&present) {
        Err(Error::InvalidArgument(format!(
            "{set} has no {extreme}; its {limit} is {bound}"
        )))
    } else {
        Err(Error::InvalidArgument(format!(
            "cannot decide whether {set} attains its {limit} {bound} as a {extreme}"
        )))
    }
}
