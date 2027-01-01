//! Equations of the first order that a group of affine maps leaves as they
//! are (P. J. Olver, Applications of Lie Groups to Differential Equations,
//! 1993, 2.5): translations, scalings, and what they generate together with
//! `y -> y + k*x`.
//!
//! The field is `(a*x + b*y + c)*d/dx + (d*x + e*y + f)*d/dy`. With `b = 0` its
//! invariants are elementary, and the equation is separable in them. With
//! `d = 0` the same goes for `x` as a function of `y`. This is a part of the
//! method `lie_group` that needs no heuristic.
//!
//! For an equation that is linear in `y'` other methods follow: see `fiber`,
//! `factor`, and `particular`.
#[allow(unused_imports)]
use crate::prelude::*;

mod factor;
mod fiber;
mod find;
mod particular;
mod reduce;
#[cfg(test)]
mod tests;

use super::reduction::{Jet, attempt, tidy};
use super::util::*;
use crate::Result;
use crate::expr::{Context, Expr, Node};

const HINT: &str = "lie_group";

/// The work for the whole method.
const WHOLE: u64 = 4_000_000;
/// The work for one of the methods for `m + n*y' = 0`.
const PART: u64 = 1_500_000;
/// Longer equations are left alone.
const LARGE: i64 = 200;

/// The coefficients `[a, b, c, d, e, f]` of a field.
type Field = [Expr; 6];

/// `x` and `y` exchanged.
fn exchanged(c: &Context, j: &Jet) -> Result<Jet> {
    let slope = div(c, &c.one(), &j.p);
    let e = xreplace(&j.e, &[(j.p.clone(), slope)])?;
    let mut other = j.clone();
    other.e = numer_denom(c, &together(c, &e)?).0;
    std::mem::swap(&mut other.x, &mut other.y);
    Ok(other)
}

/// The solutions with the constant `k`, or none.
pub(super) fn solve(c: &Context, equation: &Expr, func: &Expr, k: &Expr) -> Result<Vec<Expr>> {
    let found = attempt(WHOLE, || solutions(c, equation, func, k))?;
    Ok(found.unwrap_or_default())
}

fn solutions(c: &Context, equation: &Expr, func: &Expr, k: &Expr) -> Result<Vec<Expr>> {
    let Some(j) = Jet::first_order(c, equation, func)? else {
        return Ok(vec![]);
    };
    if c.count_ops(&j.e) > LARGE {
        return Ok(vec![]);
    }
    if let Some(coordinates) = find::lines(c, &j)? {
        let lines = reduce::lines(c, &j, &coordinates, k)?;
        let mut found = checked(c, &j, equation, func, lines.clone())?;
        if found.iter().any(|s| has(s, k)) {
            let envelope = reduce::envelope(c, &j)?;
            let mut curves = checked(c, &j, equation, func, envelope)?;
            if curves.is_empty() {
                let envelope = reduce::envelope_of(c, &j, &lines, k)?;
                curves = checked(c, &j, equation, func, envelope)?;
            }
            found.extend(curves);
            return Ok(found);
        }
    }
    let mut best: Vec<Expr> = vec![];
    // Whether the search is over.
    let mut better = |found: Vec<Expr>| {
        if !found.iter().any(|s| has(s, k)) {
            return false;
        }
        let done = !found.iter().any(has_integral);
        if done || best.is_empty() {
            best = found;
        }
        done
    };
    for field in find::fields(c, &j)? {
        let relations = by_field(c, &j, field, k)?;
        if better(checked(c, &j, equation, func, relations)?) {
            return Ok(best);
        }
    }
    if let Some(l) = Linear::new(c, &j)? {
        for method in [fiber::relations, factor::relations] {
            let relations = attempt(PART, || method(c, &l, k))?.unwrap_or_default();
            if better(checked(c, &j, equation, func, relations)?) {
                return Ok(best);
            }
        }
        let found = attempt(PART, || particular::solutions(c, &l, func, k))?;
        better(found.unwrap_or_default());
    }
    Ok(best)
}

/// `m(x, y) + n(x, y)*y' = 0`.
struct Linear {
    x: Expr,
    y: Expr,
    m: Expr,
    n: Expr,
}

impl Linear {
    fn new(c: &Context, j: &Jet) -> Result<Option<Linear>> {
        let e = expand(c, &j.e)?;
        let n = diff(c, &e, &j.p)?;
        if has(&n, &j.p) {
            return Ok(None);
        }
        Ok(Some(Linear {
            x: j.x.clone(),
            y: j.y.clone(),
            m: subs(c, &e, &j.p, &c.zero())?,
            n,
        }))
    }
}

fn by_field(c: &Context, j: &Jet, field: Field, k: &Expr) -> Result<Vec<Expr>> {
    if field[1].is_zero() {
        return reduce::relations(c, j, &field, k);
    }
    let [a, b, first, d, e, second] = field;
    if d.is_zero() {
        return reduce::relations(c, &exchanged(c, j)?, &[e, d, second, b, a, first], k);
    }
    if tidy(c, &sub(c, &a, &e)).is_zero() && tidy(c, &a2(c, &b, &d)).is_zero() {
        return reduce::around(c, j, &[a, b, first, d, e, second], k);
    }
    // With v = y + m*x the field has no x in the coefficient of d/dv.
    let gap = sub(c, &a, &e);
    let square = a2(c, &powi(c, &gap, 2), &mul(c, vec![int(c, 4), b.clone(), d]));
    let root = sqrt(c, &tidy(c, &square));
    let known = crate::assume::facts(&root).real() == Some(true);
    if !known && has_where(&root, |e| matches!(e.node(), Node::Pow(_))) {
        return Ok(vec![]);
    }
    let m = tidy(c, &div(c, &a2(c, &gap, &root), &m2(c, &int(c, 2), &b)));
    let shift = m2(c, &m, &j.x);
    let mut other = j.clone();
    let pairs = [
        (j.y.clone(), sub(c, &j.y, &shift)),
        (j.p.clone(), sub(c, &j.p, &m)),
    ];
    other.e = xreplace(&j.e, &pairs)?;
    let along = tidy(c, &sub(c, &a, &m2(c, &b, &m)));
    let across = tidy(c, &a2(c, &e, &m2(c, &m, &b)));
    let up = tidy(c, &a2(c, &second, &m2(c, &m, &first)));
    let field = [across, c.zero(), up, b, along, first];
    let back = [(j.y.clone(), a2(c, &j.y, &shift))];
    let found = reduce::relations(c, &exchanged(c, &other)?, &field, k)?;
    found.iter().map(|r| xreplace(r, &back)).collect()
}

/// The relations with the function, solved for it if possible, as far as they
/// hold.
fn checked(
    c: &Context,
    j: &Jet,
    equation: &Expr,
    func: &Expr,
    relations: Vec<Expr>,
) -> Result<Vec<Expr>> {
    let mut found = vec![];
    for r in relations {
        let r = xreplace(&r, &[(j.y.clone(), func.clone())])?;
        for s in explicit(c, j, func, &r)? {
            if !found.contains(&s) {
                found.push(s);
            }
        }
    }
    let found = defined(c, equation, func, found)?;
    Ok(super::branches::holding(c, equation, func, found))
}

/// `solutions` without the curves on which the equation has no value.
pub(super) fn defined(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    solutions: Vec<Expr>,
) -> Result<Vec<Expr>> {
    let whole = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let below = numer_denom(c, &together(c, &whole)?).1;
    let mut out = vec![];
    for s in solutions {
        if !is_eq(&s) {
            continue;
        }
        let explicit = lhs(&s) == *func && !has(&rhs(&s), func);
        if super::branches::is_infinite(&rhs(&s)) {
            continue;
        }
        if explicit && !has_order(&s) && has(&below, func) {
            let there = xreplace(&below, &[(func.clone(), rhs(&s))])?;
            if expand(c, &there)?.is_zero() {
                continue;
            }
        }
        out.push(s);
    }
    Ok(out)
}

/// Whether the function is below a root that is below a power, or in several
/// logarithms: a polynomial for it without the roots has a high degree.
fn has_tangled_roots(relation: &Expr, func: &Expr) -> bool {
    let root = |e: &Expr| {
        matches!(e.node(), Node::Pow([base, n])
            if has(base, func) && crate::assume::facts(n).integer() != Some(true))
    };
    let mut functions = 0;
    for e in crate::traverse::post_order(std::slice::from_ref(relation)) {
        match e.node() {
            Node::Pow([base, _]) if has_where(base, root) => return true,
            Node::Func(_, a) if a.iter().any(|a| has_where(a, root)) => functions += 1,
            _ => (),
        }
    }
    functions > 1
}

/// The relation solved for the function, if that is possible.
fn explicit(c: &Context, j: &Jet, func: &Expr, relation: &Expr) -> Result<Vec<Expr>> {
    if has_integral(relation) || lhs(relation) == *func && !has(&rhs(relation), func) {
        return Ok(vec![relation.clone()]);
    }
    // For these there is a power series, with less work than for the inverse.
    if super::first_order::has_conditions() && has_tangled_roots(relation, func) {
        return Ok(vec![relation.clone()]);
    }
    let known = a2(c, &j.e, func);
    let solve = || super::simp::odesimp(c, &known, relation, func, HINT);
    let mut found = attempt(super::reduction::INVERSION, solve)?.unwrap_or_default();
    found.retain(|s| lhs(s) == *func && !has(&rhs(s), func));
    if !found.is_empty() {
        let whole = j.e.clone();
        let pairs = [
            (j.p.clone(), diff(c, func, &j.x)?),
            (j.y.clone(), func.clone()),
        ];
        let whole = xreplace(&whole, &pairs)?;
        found = super::branches::holding(c, &whole, func, found);
    }
    if found.is_empty() {
        found.push(relation.clone());
    }
    Ok(found)
}
