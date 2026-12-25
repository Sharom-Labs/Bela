//! The singular points of an integrand between numbers, for numerical
//! integration: a quadrature can neither see a pole that lies between its
//! nodes, nor tell a divergent integral from a slow one.

#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::poles::real_zeros;
use crate::assume::{Fact, facts, is_number};
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::integration::Singular;
use crate::interval::finite_superset;
use crate::rule_based::within;
use crate::traverse::{has, has_node, post_order};

/// The largest integrand that is looked at, and the work that may take.
const NODES: usize = 200;
const WORK: u64 = 1_000_000;
/// More singular points than this are left to the quadrature.
const MOST_POINTS: usize = 40;
/// Of infinitely many points, those up to this distance from zero are taken.
const WINDOW: i64 = 20;
/// Zeros of a higher order are left to the expansion.
const MOST_DERIVATIVES: i64 = 6;

/// The registered search (see [`crate::integration::singular_points`]).
pub(crate) fn find(c: &Context, f: &Expr, x: &Expr, limits: [&Expr; 2]) -> Singular {
    let unknown = || Singular::Points(vec![], false);
    let nodes = post_order(std::slice::from_ref(f));
    let other = |e: &Expr| c.free_symbols(e).iter().any(|s| s != x);
    let numbers = limits
        .iter()
        .all(|e| is_number(e) && facts(e).extended_real() == Some(true));
    if nodes.len() > NODES || !numbers || other(f) {
        return unknown();
    }
    let found = within(WORK, || {
        let found = search(c, f, x, &nodes, limits);
        let failed = crate::build::take_pending_error().is_some();
        found.ok().filter(|_| !failed)
    });
    found.flatten().unwrap_or_else(unknown)
}

/// The expressions at whose zeros `nodes` may be singular, and whether these
/// are all.
fn vanishing(c: &Context, x: &Expr, nodes: &[Expr]) -> Result<(Vec<Expr>, bool)> {
    let real = c.dummy(None, &[(Fact::Real, true)], None)?;
    let is_real = |e: &Expr| facts(&c.xreplace1(e, x, &real)).extended_real() == Some(true);
    let (mut found, mut all) = (vec![], true);
    for n in nodes.iter().filter(|n| *n != x && has(n, x)) {
        match n.node() {
            Node::Add(_) | Node::Mul(_) => {}
            Node::Pow([base, power]) if has(base, x) => {
                let power = facts(power);
                if power.integer() != Some(true) || power.nonnegative() != Some(true) {
                    found.push(base.clone());
                }
            }
            Node::Pow([base, _]) => all &= facts(base).nonzero() == Some(true),
            Node::Func(kind, a) if a.len() == 1 => {
                let u = &a[0];
                match kind {
                    Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh => {}
                    Func::Erf | Func::Erfc => {}
                    Func::Atan | Func::Asinh | Func::Tanh | Func::Sech => all &= is_real(u),
                    Func::Log => found.push(u.clone()),
                    Func::Abs | Func::Sign => {
                        found.push(u.clone());
                        all &= is_real(u);
                    }
                    Func::Tan | Func::Sec => found.push(c.func_(Func::Cos, vec![u.clone()])),
                    Func::Cot | Func::Csc => found.push(c.func_(Func::Sin, vec![u.clone()])),
                    Func::Coth | Func::Csch => {
                        found.push(u.clone());
                        all &= is_real(u);
                    }
                    Func::Asin | Func::Acos | Func::Acosh | Func::Atanh => {
                        found.push(c.sub_(u, &c.one()));
                        found.push(c.add2_(u, &c.one()));
                    }
                    _ => all = false,
                }
            }
            _ => all = false,
        }
    }
    Ok((found, all))
}

/// The real zeros of `e` in the closed `domain`, and whether these are all.
fn zeros(c: &Context, e: &Expr, x: &Expr, real: &Expr, domain: &Expr) -> Result<(Vec<Expr>, bool)> {
    let (mut found, mut all) = (vec![], true);
    for factor in c.make_mul_args(e) {
        if !has(&factor, x) {
            continue;
        }
        if let Node::Pow([base, power]) = factor.node()
            && !has(power, x)
        {
            let (more, complete) = zeros(c, base, x, real, domain)?;
            found.extend(more);
            all &= complete;
            continue;
        }
        if factor == *x {
            found.push(c.zero());
            continue;
        }
        if facts(&c.xreplace1(&factor, x, real)).nonzero() == Some(true) {
            continue;
        }
        if let Some(line) = c.linear_coeffs(&factor, std::slice::from_ref(x))
            && line.iter().all(is_number)
        {
            if facts(&line[0]).zero() == Some(false) {
                found.push(c.neg_(&c.div_(&line[1], &line[0])));
                continue;
            }
        } else if let Some(zeros) = real_zeros(c, &factor, x)? {
            found.extend(zeros.into_iter().map(|(zero, _)| zero));
            continue;
        }
        let set = c.solveset_real(&factor, x);
        let points = match set {
            Ok(set) => match finite_superset(c, &set) {
                Some(points) => Some(points),
                None => match finite_superset(c, &c.intersect2(&set, domain)?) {
                    Some(points) => Some(points),
                    None => {
                        all = false;
                        let near = c.interval(&c.int(-WINDOW), &c.int(WINDOW), false, false)?;
                        let near = c.intersect2(&near, domain)?;
                        finite_superset(c, &c.intersect2(&set, &near)?)
                    }
                },
            },
            Err(_) => {
                let _ = crate::build::take_pending_error();
                None
            }
        };
        match points {
            Some(points) => found.extend(points),
            None => all = false,
        }
    }
    Ok((found, all))
}

/// The order of the zero of `u` in `x` at `p`: the first derivative that
/// isn't zero.
fn multiplicity(c: &Context, u: &Expr, x: &Expr, p: &Expr) -> Result<Option<i64>> {
    let mut derivative = u.clone();
    for order in 1..=MOST_DERIVATIVES {
        derivative = c.diff1(&derivative, x)?;
        let there = c.subs_(&derivative, x, p)?;
        if facts(&there).finite() != Some(true) {
            return Ok(None);
        }
        match facts(&there).zero() {
            Some(false) => return Ok(Some(order)),
            Some(true) => {}
            None => return Ok(None),
        }
    }
    Ok(None)
}

/// Whether the product `f` is integrable up to `p`, where the expressions
/// `vanishing` are known to be zero: by the orders of its factors, without
/// a test whether the constants of an expansion vanish.
fn integrable_product(
    c: &Context,
    f: &Expr,
    x: &Expr,
    p: &Expr,
    vanishing: &[Expr],
) -> Result<Option<bool>> {
    let mut order = c.zero();
    for factor in c.make_mul_args(f) {
        if !has(&factor, x) {
            continue;
        }
        let (mut base, power) = c.as_base_exp(&factor);
        if !is_number(&power) {
            return Ok(None);
        }
        if let Node::Func(Func::Abs, a) = base.node() {
            base = a[0].clone();
        }
        if vanishing.contains(&base) {
            let Some(zeros) = multiplicity(c, &base, x, p)? else {
                return Ok(None);
            };
            order = c.add2_(&order, &c.mul_(vec![c.int(zeros), power]));
            continue;
        }
        let there = c.subs_(&base, x, p)?;
        let there = facts(&there);
        if there.zero() != Some(false) || there.finite() != Some(true) {
            return Ok(None);
        }
    }
    Ok(facts(&c.add2_(&c.re_(&order), &c.one())).positive())
}

/// `g` with `u` or `-u` for each `Abs(u)`, for small positive `t`.
fn without_absolute_values(c: &Context, g: &Expr, t: &Expr) -> Result<Expr> {
    let mut map = crate::hash::ExprMap::default();
    for n in post_order(std::slice::from_ref(g)) {
        let Node::Func(Func::Abs, a) = n.node() else {
            continue;
        };
        if !has(&a[0], t) || has_absolute_value(&a[0]) {
            continue;
        }
        let lead = c.as_leading_term(&a[0], std::slice::from_ref(t), None, &c.one())?;
        let sign = facts(&lead);
        if sign.positive() == Some(true) {
            map.insert(n.clone(), a[0].clone());
        } else if sign.negative() == Some(true) {
            map.insert(n.clone(), c.neg_(&a[0]));
        }
    }
    Ok(if map.is_empty() {
        g.clone()
    } else {
        c.xreplace_one(g, &map)
    })
}

fn has_absolute_value(e: &Expr) -> bool {
    has_node(e, |n| matches!(n.node(), Node::Func(Func::Abs, _)))
}

/// A bound of `|f|` for a large real `x`: 1 for a sine or cosine (up to a
/// constant), in the products of `f`; `None` if there are none.
fn without_bounded_factors(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Vec<Expr>>> {
    let real = c.dummy(None, &[(Fact::Real, true)], None)?;
    let mut terms = vec![];
    let mut changed = false;
    for term in c.make_add_args(&c.expand(f)?) {
        let mut factors = vec![];
        for factor in c.make_mul_args(&term) {
            let (base, power) = c.as_base_exp(&factor);
            let bounded = match base.node() {
                Node::Func(
                    Func::Sin | Func::Cos | Func::Tanh | Func::Erf | Func::Atan | Func::Sign,
                    a,
                ) => {
                    facts(&power).positive() == Some(true)
                        && facts(&c.xreplace1(&a[0], x, &real)).extended_real() == Some(true)
                }
                _ => false,
            };
            if bounded && has(&base, x) {
                changed = true;
            } else {
                factors.push(factor);
            }
        }
        terms.push(c.mul_(factors));
    }
    Ok(changed.then_some(terms))
}

/// Whether `f` consists of powers and logarithms of `x`.
fn algebraic(f: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(f))
        .iter()
        .filter(|n| *n != x && has(n, x))
        .all(|n| match n.node() {
            Node::Add(_) | Node::Mul(_) => true,
            Node::Pow([_, power]) => is_number(power),
            Node::Func(Func::Log | Func::Abs, _) => true,
            _ => false,
        })
}

/// Whether the integral of `f` converges at infinity with the given sign.
fn tail_converges(c: &Context, f: &Expr, x: &Expr, t: &Expr, sign: i64) -> Result<Option<bool>> {
    if algebraic(f, x) {
        let far = c.subs_(f, x, &c.div_(&c.int(sign), t))?;
        let g = c.cancel(&c.div_(&far, &c.pow_(t, &c.int(2))), &[])?;
        return if has(&g, t) {
            integrable(c, &g, t)
        } else {
            Ok(Some(true))
        };
    }
    let Some(terms) = without_bounded_factors(c, f, x)? else {
        return Ok(None);
    };
    for term in terms {
        if !algebraic(&term, x) || tail_converges(c, &term, x, t, sign)? != Some(true) {
            return Ok(None);
        }
    }
    Ok(Some(true))
}

/// Whether the integral of `g` from 0 converges, by its leading term
/// `t**k*log(t)**j` for a small positive `t`; `None` if that isn't known.
fn integrable(c: &Context, g: &Expr, t: &Expr) -> Result<Option<bool>> {
    if !has(g, t) {
        return Ok(Some(true));
    }
    let expanded = c.expand(g)?;
    let size = |e: &Expr| post_order(std::slice::from_ref(e)).len();
    let g = if size(&expanded) <= 2 * size(g) {
        &expanded
    } else {
        g
    };
    let g = &without_absolute_values(c, g, t)?;
    let mut lead = c.as_leading_term(g, std::slice::from_ref(t), None, &c.one())?;
    if matches!(lead.node(), Node::Add(_)) && logarithms(c, &lead, t).is_none() {
        lead = c.as_leading_term(&lead, std::slice::from_ref(t), None, &c.one())?;
    }
    // The powers of `t`, `log(t)`, `log(log(t))`, ...
    let mut powers = vec![c.zero()];
    for factor in c.make_mul_args(&lead) {
        if !has(&factor, t) {
            if facts(&factor).finite() == Some(false) {
                return Ok(None);
            }
            continue;
        }
        let (base, power) = c.as_base_exp(&factor);
        if has(&power, t) || !is_number(&power) {
            return Ok(None);
        }
        let depth = if base == *t {
            0
        } else if let Some(depth) = logarithms(c, &base, t) {
            depth
        } else {
            return Ok(None);
        };
        powers.resize(powers.len().max(depth + 1), c.zero());
        powers[depth] = c.add2_(&powers[depth], &power);
    }
    // The first power other than -1 decides; `log(t)` grows as `t` shrinks.
    for (depth, power) in powers.iter().enumerate() {
        let above = c.add2_(&c.re_(power), &c.one());
        let above = facts(&above);
        if above.zero() != Some(true) {
            return Ok(if depth == 0 {
                above.positive()
            } else {
                above.negative()
            });
        }
    }
    Ok(Some(false))
}

/// How many logarithms are nested in `e`, which is as large as one of them:
/// 1 for `log(t) + I*pi`, 2 for `log(-log(t))`.
fn logarithms(c: &Context, e: &Expr, t: &Expr) -> Option<usize> {
    let one = |parts: Vec<Expr>| {
        let mut parts = parts.into_iter().filter(|u| has(u, t));
        parts.next().filter(|_| parts.next().is_none())
    };
    let term = one(c.make_add_args(e))?;
    let factor = one(c.make_mul_args(&term))?;
    let Node::Func(Func::Log, a) = factor.node() else {
        return None;
    };
    let mut powers = c.make_mul_args(&a[0]).into_iter().filter(|u| has(u, t));
    if powers.all(|u| c.as_base_exp(&u).0 == *t) {
        return Some(1);
    }
    logarithms(c, &a[0], t).map(|depth| depth + 1)
}

fn search(c: &Context, f: &Expr, x: &Expr, nodes: &[Expr], [a, b]: [&Expr; 2]) -> Result<Singular> {
    let (lo, hi) = match c.is_lt(a, b) {
        Some(true) => (a, b),
        Some(false) => (b, a),
        None => return Ok(Singular::Points(vec![], false)),
    };
    let (candidates, mut all) = vanishing(c, x, nodes)?;
    let real = c.dummy(None, &[(Fact::Real, true)], None)?;
    let domain = c.interval(lo, hi, false, false)?;
    // The points, each with the expressions that vanish there.
    let mut points: Vec<(Expr, Vec<Expr>)> = vec![];
    for e in &candidates {
        let (found, complete) = zeros(c, e, x, &real, &domain)?;
        all &= complete;
        for p in found {
            if let Some((_, vanishing)) = points.iter_mut().find(|(q, _)| *q == p) {
                vanishing.push(e.clone());
            } else if facts(&p).extended_real() != Some(false) {
                points.push((p, vec![e.clone()]));
            }
        }
    }
    if points.len() > MOST_POINTS {
        return Ok(Singular::Points(vec![], false));
    }
    let t = c.dummy(None, &[(Fact::Positive, true)], None)?;
    // The integrand at the distance `t` from `p`, to its right or left.
    let beside = |p: &Expr, right: bool| {
        let at = if right { c.add2_(p, &t) } else { c.sub_(p, &t) };
        c.subs_(f, x, &at)
    };
    let mut inside = vec![];
    for (p, vanishing) in points {
        if !is_number(&p) || facts(&p).finite() != Some(true) {
            all = false;
            continue;
        }
        let sides = [
            (c.is_lt(lo, &p), c.is_lt(&p, lo)),
            (c.is_lt(&p, hi), c.is_lt(hi, &p)),
        ];
        if sides.iter().any(|side| side.1 == Some(true)) {
            continue;
        }
        if sides.iter().any(|side| side.0.is_none()) {
            all = false;
            continue;
        }
        let [left, right] = sides.map(|side| side.0 == Some(true));
        let product = integrable_product(c, f, x, &p, &vanishing)?;
        for (_, right) in [(left, false), (right, true)].iter().filter(|side| side.0) {
            let converges = match product {
                Some(_) => product,
                None => integrable(c, &beside(&p, *right)?, &t)?,
            };
            match converges {
                Some(true) => {}
                Some(false) => return Ok(Singular::Divergent),
                None => all = false,
            }
        }
        if left && right {
            inside.push(p);
        }
    }
    for (end, sign) in [(lo, -1), (hi, 1)] {
        if facts(end).infinite() != Some(true) {
            continue;
        }
        let tail = tail_converges(c, f, x, &t, sign)?;
        match tail {
            Some(true) => {}
            Some(false) => return Ok(Singular::Divergent),
            None => all = false,
        }
    }
    let mut ordered = true;
    inside.sort_by(|p, q| match (c.is_lt(p, q), c.is_lt(q, p)) {
        (Some(true), _) => std::cmp::Ordering::Less,
        (_, Some(true)) => std::cmp::Ordering::Greater,
        _ => {
            ordered = false;
            std::cmp::Ordering::Equal
        }
    });
    if !ordered {
        return Ok(Singular::Points(vec![], false));
    }
    Ok(Singular::Points(inside, all))
}
