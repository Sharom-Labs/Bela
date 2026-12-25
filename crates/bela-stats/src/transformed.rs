//! The density of a function `h(X)` of one continuous random variable, and of
//! a linear combination of independent normal ones.
//!
//! The range of `X` splits where `h` is not monotonic. On each part `h` has
//! one inverse `g`, and contributes `f(g(y))*|g'(y)|` for the `y` that `h`
//! takes there, and nothing for others: `X**2` has no density at -1, and for a
//! positive `X` only one of the roots `-sqrt(y)` and `sqrt(y)` counts.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::*;

use super::{StatsClass, class_of, random_symbols, rv_pspace, rv_symbol, value_error};
use crate::assume::{facts, is_number};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

/// A density as a function, and the ends of the values it has one for.
pub(crate) struct Transformed {
    pub(crate) density: Expr,
    pub(crate) low: Expr,
    pub(crate) high: Expr,
}

/// One inverse of `h` with the part of the density that it gives.
struct Inverse {
    /// The preimage of `y`.
    preimage: Expr,
    term: Expr,
}

/// `h` is monotonic between `low` and `high` in the image by `inverse`.
struct Branch {
    inverse: usize,
    low: Expr,
    high: Expr,
}

fn is_infinite(e: &Expr) -> bool {
    facts(e).infinite() == Some(true)
}

fn value(c: &Context, e: &Expr) -> Option<num_complex::Complex64> {
    let z = crate::numeric::complex_value_evalf(c, e);
    let failed = crate::build::take_pending_error().is_some();
    z.filter(|_| !failed)
}

/// A real number, or an infinity.
fn real_value(c: &Context, e: &Expr) -> Option<f64> {
    match e.node() {
        Node::Special(Special::Infinity) => Some(f64::INFINITY),
        Node::Special(Special::NegativeInfinity) => Some(f64::NEG_INFINITY),
        _ if is_number(e) => value(c, e)
            .filter(|z| z.re.is_finite() && z.im == 0.0)
            .map(|z| z.re),
        _ => None,
    }
}

/// A point strictly between `low` and `high`.
fn between(c: &Context, low: &Expr, high: &Expr) -> Expr {
    match (is_infinite(low), is_infinite(high)) {
        (true, true) => c.zero(),
        (true, false) => c.sub_(high, &c.one()),
        (false, true) => c.add2_(low, &c.one()),
        (false, false) => c.div_(&c.add2_(low, high), &c.int(2)),
    }
}

/// The finitely many members of a set, if its form shows them.
fn members(c: &Context, set: &Expr) -> Option<Vec<Expr>> {
    match crate::set_node::set_kind(set)? {
        Compound::EmptySet => Some(vec![]),
        Compound::FiniteSet => Some(c.elements(set).to_vec()),
        _ => None,
    }
}

/// The monotonic branches of `h`, a function of `t` alone, on `set`. `None`
/// when they can't be told.
fn branches(
    c: &Context,
    h: &Expr,
    t: &Expr,
    set: &Expr,
    (y, inverses): (&Expr, &[Inverse]),
) -> Result<Option<Vec<Branch>>> {
    if c.free_symbols(h).iter().any(|s| s != t)
        || crate::set_node::set_kind(set) != Some(Compound::Interval)
    {
        return Ok(None);
    }
    let ends = [&set.args()[0], &set.args()[1]];
    let (Some(first), Some(last)) = (real_value(c, ends[0]), real_value(c, ends[1])) else {
        return Ok(None);
    };
    let slope = c.diff1(h, t)?;
    let turning = crate::ext::solve::solveset(c, &slope, t, set);
    let singular = c.singularities(&slope, t, set);
    let (Ok(turning), Ok(singular)) = (turning, singular) else {
        return Ok(None);
    };
    let (Some(turning), Some(singular)) = (members(c, &turning), members(c, &singular)) else {
        return Ok(None);
    };
    let mut points = vec![];
    for p in turning.into_iter().chain(singular) {
        let Some(v) = real_value(c, &p) else {
            return Ok(None);
        };
        if first < v && v < last {
            points.push((v, p));
        }
    }
    points.push((first, ends[0].clone()));
    points.push((last, ends[1].clone()));
    points.sort_by(|p, q| p.0.total_cmp(&q.0));
    points.dedup_by(|p, q| p.1 == q.1);
    let mut found = vec![];
    for w in points.windows(2) {
        let [(p, at_p), (q, at_q)] = w else {
            unreachable!()
        };
        let from = c.limit(h, t, at_p, "+")?;
        let to = c.limit(h, t, at_q, "-")?;
        let (Some(u), Some(v)) = (real_value(c, &from), real_value(c, &to)) else {
            return Ok(None);
        };
        let (low, high) = if u < v {
            (from, to)
        } else if v < u {
            (to, from)
        } else {
            return Ok(None);
        };
        let sample = between(c, &low, &high);
        let mut fitting = vec![];
        for (k, inverse) in inverses.iter().enumerate() {
            let at = c.subs_(&inverse.preimage, y, &sample)?;
            let Some(z) = value(c, &at) else {
                return Ok(None);
            };
            if z.im.abs() <= 1e-9 * (1.0 + z.re.abs()) && *p < z.re && z.re < *q {
                fitting.push(k);
            }
        }
        let [inverse] = fitting[..] else {
            return Ok(None);
        };
        found.push(Branch { inverse, low, high });
    }
    Ok(Some(found))
}

/// The sum of the terms of the `branches` where each applies.
fn assemble(
    c: &Context,
    y: &Expr,
    inverses: &[Inverse],
    branches: &[Branch],
) -> Result<Option<Transformed>> {
    let mut ends: Vec<(f64, Expr)> = vec![];
    for b in branches {
        for e in [&b.low, &b.high] {
            let Some(v) = real_value(c, e) else {
                return Ok(None);
            };
            if !ends.iter().any(|(_, known)| known == e) {
                ends.push((v, e.clone()));
            }
        }
    }
    ends.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (Some((_, low)), Some((_, high))) = (ends.first().cloned(), ends.last().cloned()) else {
        return Ok(None);
    };
    // Which terms count on each interval between consecutive ends.
    let mut pieces: Vec<(Expr, Expr, Vec<usize>)> = vec![];
    for w in ends.windows(2) {
        let [(u, from), (v, to)] = w else {
            unreachable!()
        };
        let mut used: Vec<usize> = vec![];
        for b in branches {
            let (Some(p), Some(q)) = (real_value(c, &b.low), real_value(c, &b.high)) else {
                return Ok(None);
            };
            if p <= *u && *v <= q {
                used.push(b.inverse);
            }
        }
        used.sort_unstable();
        used.dedup();
        match pieces.last_mut() {
            Some((_, end, same)) if *same == used => *end = to.clone(),
            _ => pieces.push((from.clone(), to.clone(), used)),
        }
    }
    let mut outside = vec![];
    if !is_infinite(&low) {
        outside.push(c.sub_(&low, &c.one()));
    }
    if !is_infinite(&high) {
        outside.push(c.add2_(&high, &c.one()));
    }
    // The density of `X` may be zero by itself for the other preimages.
    let mut by_itself = true;
    let mut vanishes = |at: &Expr, unused: &dyn Fn(usize) -> bool| -> Result<()> {
        for (k, inverse) in inverses.iter().enumerate() {
            if unused(k) {
                by_itself &= matches!(c.subs_(&inverse.term, y, at), Ok(v) if v.is_zero());
            }
        }
        Ok(())
    };
    for at in &outside {
        vanishes(at, &|_| true)?;
    }
    for (from, to, used) in &pieces {
        vanishes(&between(c, from, to), &|k| !used.contains(&k))?;
    }
    let sum = |used: &[usize]| c.add(used.iter().map(|k| inverses[*k].term.clone()));
    let density = if by_itself {
        sum(&(0..inverses.len()).collect::<Vec<_>>())?
    } else {
        let mut pairs = vec![];
        for (from, to, used) in &pieces {
            let above = c.relational(Compound::StrictLessThan, from, y)?;
            let below = c.relational(Compound::StrictLessThan, y, to)?;
            pairs.push((sum(used)?, c.and_or(true, vec![above, below])?));
        }
        pairs.push((c.zero(), c.boolean(true)));
        c.piecewise_new(pairs, true)?
    };
    Ok(Some(Transformed {
        density: c.lambda1(y, &density)?,
        low,
        high,
    }))
}

/// The density of `expr`, a function of the variable of the single space `ps`.
pub(crate) fn density(c: &Context, ps: &Expr, expr: &Expr) -> Result<Transformed> {
    let variable = c.pspace_value(ps)?;
    let y = c.real_dummy("y");
    let reals = c.set_singleton(Compound::Reals);
    let mut solutions = crate::ext::solve::solveset(c, &c.sub(expr, &y)?, &variable, &reals)?;
    if let Node::Compound(Compound::Intersection, a) = solutions.node()
        && a.len() == 2
        && a[0] == reals
    {
        solutions = a[1].clone();
    }
    if !matches!(solutions.node(), Node::Compound(Compound::FiniteSet, _)) {
        return Err(value_error(format!(
            "Can not solve {} for {}",
            crate::display::to_str(expr),
            crate::display::to_str(&variable)
        )));
    }
    let fx = c.pspace_density(ps)?;
    let mut inverses = vec![];
    for g in solutions.args() {
        let slope = c.func(Func::Abs, &[c.diff1(g, &y)?])?;
        let term = c.mul([c.call_density(&fx, std::slice::from_ref(g))?, slope])?;
        inverses.push(Inverse {
            preimage: g.clone(),
            term,
        });
    }
    let set = c.pspace_set(ps)?;
    let t = c.real_dummy("t");
    let h = c.subs_(expr, &variable, &t)?;
    let found = branches(c, &h, &t, &set, (&y, &inverses));
    let _ = crate::build::take_pending_error();
    if let Ok(Some(found)) = found
        && let Some(result) = assemble(c, &y, &inverses, &found)?
    {
        return Ok(result);
    }
    // With parameters: each preimage counts where it is real and in the set.
    let (low, high) = match crate::set_node::set_kind(&set) {
        Some(Compound::Interval) => (set.args()[0].clone(), set.args()[1].clone()),
        _ => return Err(crate::Error::NotImplemented("a density on this set".into())),
    };
    let mut terms = vec![];
    for inverse in &inverses {
        let (re, im) = (c.re_(&inverse.preimage), c.im_(&inverse.preimage));
        let conditions = vec![
            c.relational(Compound::Equality, &im, &c.zero())?,
            c.relational(Compound::LessThan, &low, &re)?,
            c.relational(Compound::LessThan, &re, &high)?,
        ];
        let condition = c.and_or(true, conditions)?;
        let otherwise = (c.zero(), c.boolean(true));
        terms.push(c.piecewise_new(vec![(inverse.term.clone(), condition), otherwise], true)?);
    }
    Ok(Transformed {
        density: c.lambda1(&y, &c.add(terms)?)?,
        low: c.special(Special::NegativeInfinity),
        high: c.special(Special::Infinity),
    })
}

/// The distribution of a linear combination of independent normal variables,
/// which is normal; `None` for others.
pub(crate) fn normal_combination(c: &Context, expr: &Expr) -> Result<Option<Expr>> {
    let mut variables = random_symbols(expr);
    variables.dedup();
    if variables.len() < 2 {
        return Ok(None);
    }
    let mut dummies = vec![];
    let mut moments = vec![];
    let mut plain = expr.clone();
    for v in &variables {
        let space = rv_pspace(v);
        if class_of(space) != Some(StatsClass::SingleContinuousPSpace) {
            return Ok(None);
        }
        let law = &space.args()[1];
        if class_of(law) != Some(StatsClass::NormalDistribution)
            || law.args().iter().any(super::is_random)
            || rv_symbol(v) != &space.args()[0]
        {
            return Ok(None);
        }
        moments.push((law.args()[0].clone(), law.args()[1].clone()));
        let t = c.real_dummy("t");
        plain = c.xreplace1(&plain, v, &t);
        dummies.push(t);
    }
    let Some(line) = c.linear_coeffs(&plain, &dummies) else {
        return Ok(None);
    };
    let (weights, shift) = line.split_at(dummies.len());
    if weights
        .iter()
        .any(|w| facts(w).real() != Some(true) || facts(w).zero() != Some(false))
    {
        return Ok(None);
    }
    let mut mean = shift.to_vec();
    let mut variance = vec![];
    let two = c.int(2);
    for (w, (m, s)) in weights.iter().zip(moments) {
        mean.push(c.mul([w.clone(), m])?);
        variance.push(c.mul([c.pow(w, &two)?, c.pow(&s, &two)?])?);
    }
    let deviation = c.sqrt(&c.add(variance)?)?;
    c.stats_new(
        StatsClass::NormalDistribution,
        vec![c.add(mean)?, deviation],
    )
    .map(Some)
}
