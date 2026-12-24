//! The parameter values for which an integrand has no pole between the
//! limits. `1/(x**2 + a)` has one between 0 and 1 exactly for `a` in
//! `[-1, 0]`: the zeros of a denominator are solved for the parameter, not
//! for `x`, so the condition is on the parameter itself.

#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::assume::{Fact, facts};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::traverse::has;

/// A factor of a denominator, and when it has no zero between the limits.
pub(crate) struct PoleFree {
    pub(crate) factor: Expr,
    pub(crate) condition: Expr,
}

/// The work that finding one condition may take.
const WORK: u64 = 200_000;

/// The factors of the denominator of `f` whose zeros between `a` and `b` are
/// described by a condition on the parameters. An integral over such a zero
/// diverges, so no value is lost by the condition.
pub(crate) fn pole_free(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Vec<PoleFree> {
    let symbols = c.free_symbols(f);
    let ordered = c.is_lt(a, b).or_else(|| c.is_lt(b, a)).is_some();
    let within = |e: &Expr| facts(e).extended_real() == Some(true);
    if symbols.len() < 2 || !symbols.contains(x) || !ordered || !within(a) || !within(b) {
        return vec![];
    }
    let Ok(cancelled) = c.cancel(f, &[]) else {
        return vec![];
    };
    let Ok(denominator) = c.factor(&c.as_numer_denom(&cancelled).1, &[]) else {
        let _ = crate::build::take_pending_error();
        return vec![];
    };
    let mut found = vec![];
    for factor in c.make_mul_args(&denominator) {
        let (base, power) = c.as_base_exp(&factor);
        // A root is integrable at a simple zero.
        if !has(&base, x) || c.is_ge(&power, &c.one()) != Some(true) {
            continue;
        }
        let (condition, used) = bela_par::work::limited(WORK, || without_zero(c, &base, x, a, b));
        match condition {
            Ok(Some(condition)) if used.is_some() => found.push(PoleFree {
                factor: base,
                condition,
            }),
            Ok(_) => {}
            Err(_) => {
                let _ = crate::build::take_pending_error();
            }
        }
    }
    found
}

/// When `d` has no zero between `a` and `b`, for `d = u*A(x) + v*B(x)` with
/// parameters `u` and `v`: `v/u` isn't a value of `-A/B` there.
fn without_zero(c: &Context, d: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
    // The parts of `d` by their parameters.
    let mut parts: Vec<(Expr, Vec<Expr>)> = vec![];
    for term in c.make_add_args(&c.expand_(d)) {
        let (parameters, variable): (Vec<Expr>, Vec<Expr>) =
            c.make_mul_args(&term).into_iter().partition(|e| !has(e, x));
        let (numbers, parameters): (Vec<Expr>, Vec<Expr>) = parameters
            .into_iter()
            .partition(|e| c.free_symbols(e).is_empty());
        let variable = c.mul_([numbers, variable].concat());
        if c.free_symbols(&variable).iter().any(|s| s != x) {
            return Ok(None);
        }
        let parameters = c.mul_(parameters);
        match parts.iter_mut().find(|(p, _)| *p == parameters) {
            Some((_, terms)) => terms.push(variable),
            None => parts.push((parameters, vec![variable])),
        }
    }
    // The part without parameters first.
    parts.sort_by_key(|(p, _)| !c.free_symbols(p).is_empty());
    let [(u, first), (v, second)] = &parts[..] else {
        return Ok(None);
    };
    let (first, second) = (c.add_(first.clone()), c.add_(second.clone()));
    // A common zero of both is a pole for all parameters.
    if has(&first, x) && has(&second, x) {
        let polynomial = |e: &Expr| c.as_poly_opt(e, std::slice::from_ref(x));
        let (Some(p), Some(q)) = (polynomial(&first)?, polynomial(&second)?) else {
            return Ok(None);
        };
        if c.poly_degree(&c.poly_gcd2(&p, &q)?, 0) != Some(0) {
            return Ok(None);
        }
    }
    let real = c.dummy(None, &[(Fact::Real, true)], None)?;
    let boundary = c.xreplace1(&c.neg_(&c.div_(&first, &second)), x, &real);
    let (lo, hi) = if c.is_lt(b, a) == Some(true) {
        (b, a)
    } else {
        (a, b)
    };
    let values = c.function_range(&boundary, &real, &c.interval(lo, hi, false, false)?)?;
    let Some(outside) = not_in(c, &c.div_(v, u), &values)? else {
        return Ok(None);
    };
    if c.free_symbols(u).is_empty() {
        return Ok(Some(outside));
    }
    let nonzero = c.relational(Compound::Unequality, u, &c.zero())?;
    Ok(Some(c.and_or(true, vec![nonzero, outside])?))
}

/// The condition that `w` isn't in `set`, a union of real intervals and
/// numbers.
fn not_in(c: &Context, w: &Expr, set: &Expr) -> Result<Option<Expr>> {
    let mut pieces = vec![];
    for piece in match crate::set_node::set_kind(set) {
        Some(Compound::Union) => set.args().to_vec(),
        _ => vec![set.clone()],
    } {
        match crate::set_node::set_kind(&piece) {
            Some(Compound::EmptySet) => {}
            Some(Compound::Interval | Compound::FiniteSet) => pieces.push(piece),
            _ => return Ok(None),
        }
    }
    let is_real = facts(w).extended_real() == Some(true);
    if !is_real && !matches!(w.node(), Node::Symbol(_)) {
        // The parts of a quotient of complex parameters are long.
        let mut outside = vec![];
        for piece in pieces {
            outside.push(c.not(&c.contains_new(w, &piece, true)?)?);
        }
        return Ok(Some(c.and_or(true, outside)?));
    }
    let re = c.re_(w);
    let mut outside = vec![];
    for piece in pieces {
        if crate::set_node::set_kind(&piece) == Some(Compound::FiniteSet) {
            for point in c.elements(&piece) {
                outside.push(c.relational(Compound::Unequality, &re, point)?);
            }
            continue;
        }
        let ends = piece.args();
        let open = |e: &Expr| matches!(e.node(), Node::Special(Special::True));
        let relation = |open| {
            if open {
                Compound::LessThan
            } else {
                Compound::StrictLessThan
            }
        };
        let mut sides = vec![];
        if facts(&ends[0]).infinite() != Some(true) {
            sides.push(c.relational(relation(open(&ends[2])), &re, &ends[0])?);
        }
        if facts(&ends[1]).infinite() != Some(true) {
            sides.push(c.relational(relation(open(&ends[3])), &ends[1], &re)?);
        }
        outside.push(c.and_or(false, sides)?);
    }
    let outside = c.and_or(true, outside)?;
    if is_real {
        return Ok(Some(outside));
    }
    let off_axis = c.relational(Compound::Unequality, &c.im_(w), &c.zero())?;
    Ok(Some(c.and_or(false, vec![off_axis, outside])?))
}
