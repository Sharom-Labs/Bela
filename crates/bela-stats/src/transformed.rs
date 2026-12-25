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

/// A density as a function, and where the values it has one for begin.
pub(crate) struct Transformed {
    pub(crate) density: Expr,
    pub(crate) low: Expr,
    pub(crate) cdf: Option<Expr>,
}

/// One inverse of `h` with the part of the density that it gives.
struct Inverse {
    /// The preimage of `y`.
    preimage: Expr,
    term: Expr,
    on_branch: Expr,
}

/// `h` is monotonic between `low` and `high` in the image by `inverse`.
struct Branch {
    inverse: usize,
    low: Expr,
    high: Expr,
    source_low: Expr,
    source_high: Expr,
    increasing: bool,
}

fn is_infinite(e: &Expr) -> bool {
    facts(e).infinite() == Some(true)
}

/// The real and the imaginary part of a number.
fn value(c: &Context, e: &Expr) -> Option<(f64, f64)> {
    let z = crate::numeric::complex_value_evalf(c, e).map(|z| (z.re, z.im));
    let failed = crate::build::take_pending_error().is_some();
    z.filter(|_| !failed)
}

/// A real number, or an infinity.
fn real_value(c: &Context, e: &Expr) -> Option<f64> {
    match e.node() {
        Node::Special(Special::Infinity) => Some(f64::INFINITY),
        Node::Special(Special::NegativeInfinity) => Some(f64::NEG_INFINITY),
        _ if is_number(e) => value(c, e)
            .filter(|(re, im)| re.is_finite() && *im == 0.0)
            .map(|(re, _)| re),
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
            let Some((re, im)) = value(c, &at) else {
                return Ok(None);
            };
            if im.abs() <= 1e-9 * (1.0 + re.abs()) && *p < re && re < *q {
                fitting.push(k);
            }
        }
        let [inverse] = fitting[..] else {
            return Ok(None);
        };
        found.push(Branch {
            inverse,
            low,
            high,
            source_low: at_p.clone(),
            source_high: at_q.clone(),
            increasing: u < v,
        });
    }
    Ok(Some(found))
}

/// The sum of the terms of the `branches` where each applies.
fn assemble(
    c: &Context,
    y: &Expr,
    inverses: &[Inverse],
    branches: &[Branch],
    law: &Expr,
    want_cdf: bool,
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
    let Some((_, low)) = ends.first().cloned() else {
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
    let sum = |used: &[usize]| c.add(used.iter().map(|k| inverses[*k].on_branch.clone()));
    let density = if let [(from, to, used)] = &pieces[..]
        && is_infinite(from)
        && is_infinite(to)
    {
        sum(used)?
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
    let cdf = if want_cdf {
        let at = |point: &Expr| -> Result<Expr> {
            if matches!(point.node(), Node::Special(Special::NegativeInfinity)) {
                Ok(c.zero())
            } else if matches!(point.node(), Node::Special(Special::Infinity)) {
                Ok(c.one())
            } else if class_of(law) == Some(StatsClass::UniformDistribution) {
                // These arguments are in the source support on this chart.
                c.div(
                    &c.sub(point, &law.args()[0])?,
                    &c.sub(&law.args()[1], &law.args()[0])?,
                )
            } else {
                c.dist_cdf(law, point)
            }
        };
        let rel = |lhs, rhs| c.relational(Compound::LessThan, lhs, rhs);
        let mut pairs = vec![(c.zero(), rel(y, &low)?)];
        for w in ends.windows(2) {
            let [(u, _), (v, to)] = w else { unreachable!() };
            let mut mass = vec![];
            for branch in branches {
                let Some(left) = real_value(c, &branch.low) else {
                    return Ok(None);
                };
                let Some(right) = real_value(c, &branch.high) else {
                    return Ok(None);
                };
                if *v <= left {
                    continue;
                }
                let fixed_low = at(&branch.source_low)?;
                let fixed_high = at(&branch.source_high)?;
                mass.push(if right <= *u {
                    c.sub(&fixed_high, &fixed_low)?
                } else {
                    let preimage = at(&c.re_(&inverses[branch.inverse].preimage))?;
                    if branch.increasing {
                        c.sub(&preimage, &fixed_low)?
                    } else {
                        c.sub(&fixed_high, &preimage)?
                    }
                });
            }
            pairs.push((c.add(mass)?, rel(y, to)?));
        }
        pairs.push((c.one(), c.boolean(true)));
        Some(c.lambda1(y, &c.piecewise_new(pairs, true)?)?)
    } else {
        None
    };
    Ok(Some(Transformed {
        density: c.lambda1(y, &density)?,
        low,
        cdf,
    }))
}

/// The density of `expr`, a function of the variable of the single space `ps`.
pub(crate) fn density(c: &Context, ps: &Expr, expr: &Expr) -> Result<Transformed> {
    distribution(c, ps, expr, false)
}

pub(crate) fn distribution(
    c: &Context,
    ps: &Expr,
    expr: &Expr,
    want_cdf: bool,
) -> Result<Transformed> {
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
    let law = &ps.args()[1];
    let t = c.real_dummy("t");
    let h = c.subs_(expr, &variable, &t)?;
    let derivative = c.diff1(&h, &t)?;
    let mut inverses = vec![];
    for g in solutions.args() {
        let slope = c.func(Func::Abs, &[c.diff1(g, &y)?])?;
        let term = c.mul([c.call_density(&fx, std::slice::from_ref(g))?, slope])?;
        // Radicals for a real preimage can involve complex intermediate
        // values (e.g. Cardano's cubic). Use the real representative on
        // the selected branch to avoid a spurious imaginary roundoff.
        let preimage = c.re_(g);
        let jacobian = c.func(Func::Abs, &[c.subs_(&derivative, &t, &preimage)?])?;
        let kernel = if class_of(law) == Some(StatsClass::UniformDistribution) {
            // The selected branch already restricts the preimage to support.
            c.div(&c.one(), &c.sub(&law.args()[1], &law.args()[0])?)?
        } else {
            c.call_density(&fx, &[preimage])?
        };
        let on_branch = c.div(&kernel, &jacobian)?;
        inverses.push(Inverse {
            preimage: g.clone(),
            term,
            on_branch,
        });
    }
    let set = c.pspace_set(ps)?;
    let found = branches(c, &h, &t, &set, (&y, &inverses));
    let _ = crate::build::take_pending_error();
    if let Ok(Some(found)) = found
        && let Some(result) = assemble(c, &y, &inverses, &found, law, want_cdf)?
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
        cdf: None,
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
    let mut names = std::collections::HashSet::new();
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
            || !names.insert(rv_symbol(v))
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
    if shift.iter().any(|s| facts(s).real() != Some(true)) {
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
