//! Equations without the independent variable, also after a change of both.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{
    INVERSION, Jet, Zero, attempt, first_order, is_zero, primitive, tidy, unknown, vanishes,
    vanishes_for, without_jumps,
};
use crate::Result;
use crate::expr::{Context, Expr, Func};
use crate::ode::riccati::linearization::numeric;
use crate::ode::util::*;
use crate::solve::SolveFlags;

/// The value and the slope at a point.
pub(in crate::ode) struct Start {
    pub x: Expr,
    pub y: Expr,
    pub p: Expr,
}

fn close(c: &Context, a: &Expr, b: &Expr) -> bool {
    if is_zero(c, &sub(c, a, b)) {
        return true;
    }
    let (Some(a), Some(b)) = (numeric(c, a, &[]), numeric(c, b, &[])) else {
        return false;
    };
    (a - b).norm() <= 1e-9 * (a.norm() + b.norm()).max(1.0)
}

/// `value` with the values of `k` for which it is `target` at `at`.
pub(super) fn fixed(
    c: &Context,
    value: &Expr,
    x: &Expr,
    k: &Expr,
    at: &Expr,
    target: &Expr,
) -> Result<Vec<Expr>> {
    let there = subs(c, value, x, at)?;
    if has_infinity(&there) || !has(&there, k) {
        return Ok(vec![]);
    }
    // Without the root, and the branch chosen after.
    let squares = sub(c, &powi(c, &there, 2), &powi(c, target, 2));
    let equation = if has_func(&there, Func::Log) || has_func(&there, Func::Exp) {
        sub(c, &there, target)
    } else {
        squares
    };
    let flags = SolveFlags {
        check: false,
        any_branch: true,
        ..SolveFlags::default()
    };
    let Some(found) = attempt(INVERSION, || solve_list(c, &equation, k, flags))? else {
        return Ok(vec![]);
    };
    let mut out: Vec<Expr> = vec![];
    for constant in found {
        if has(&constant, k) || has_infinity(&constant) {
            continue;
        }
        let there = subs(c, &there, k, &constant)?;
        if has_infinity(&there) || !close(c, &there, target) {
            continue;
        }
        let value = subs(c, value, k, &constant)?;
        if !has_infinity(&value) && !out.contains(&value) {
            out.push(value);
        }
    }
    Ok(out)
}

/// `y'` as functions of `y` and of the constant `k`.
fn slopes(c: &Context, j: &Jet, k: &Expr) -> Result<Vec<Expr>> {
    let mut out: Vec<Expr> = vec![];
    for r in j.accelerations(c)? {
        let mirrored = xreplace(&r, &[(j.p.clone(), neg(c, &j.p))])?;
        let even = is_zero(c, &tidy(c, &sub(c, &r, &mirrored)));
        let mut found = vec![];
        if even {
            // The square of the slope often has a linear equation.
            let w = unknown(c, "w", &j.y)?;
            let r = subs(c, &r, &j.p, &sqrt(c, &w))?;
            let equation = sub(c, &diff(c, &w, &j.y)?, &m2(c, &int(c, 2), &r));
            for square in first_order(c, &expand(c, &equation)?, &w, k)? {
                let root = sqrt(c, &shorter(c, &square)?);
                found.push(neg(c, &root));
                found.push(root);
            }
        }
        if found.is_empty() {
            let slope = unknown(c, "p", &j.y)?;
            let r = tidy(c, &div(c, &r, &j.p));
            let r = xreplace(&r, &[(j.p.clone(), slope.clone())])?;
            let equation = sub(c, &diff(c, &slope, &j.y)?, &r);
            found = first_order(c, &equation, &slope, k)?;
        }
        for p in found {
            let second = m2(c, &p, &diff(c, &p, &j.y)?);
            let left = j.at(&j.y, &p, &second)?;
            if !p.is_zero() && !out.contains(&p) && vanishes(c, &left, &j.y) {
                out.push(p);
            }
        }
        bela_core::interrupt::check_work()?;
    }
    Ok(out)
}

fn shorter(c: &Context, e: &Expr) -> Result<Expr> {
    let other = attempt(200_000, || factor(c, e))?;
    Ok(other
        .filter(|o| c.count_ops(o) < c.count_ops(e))
        .unwrap_or_else(|| e.clone()))
}

/// The relation solved for the function where that is possible, without the
/// solutions that don't satisfy the equation. If one satisfies it for some
/// values of the constants only, the relation is the better answer, as it holds
/// for all. Of a solution with jumps and the one without, the second is given,
/// if it also has the value and the slope at the start.
fn inverted(
    c: &Context,
    j: &Jet,
    func: &Expr,
    relation: &Expr,
    k: &[Expr],
    start: Option<&Start>,
) -> Result<Vec<Expr>> {
    if has_integral(relation) {
        return Ok(vec![relation.clone()]);
    }
    let x = &func.args()[0];
    // Its symbols are no constants.
    let known = a2(c, &j.e, func);
    let solve = || crate::ode::simp::odesimp(c, &known, relation, func, super::HINT);
    let Some(found) = attempt(INVERSION, solve)? else {
        return Ok(vec![relation.clone()]);
    };
    let solves = |value: &Expr| -> Result<Zero> {
        let first = diff(c, value, x)?;
        let second = diff(c, &first, x)?;
        Ok(vanishes_for(c, &j.at(value, &first, &second)?, x, k))
    };
    let mut out: Vec<Expr> = vec![];
    'solutions: for s in found {
        if lhs(&s) != *func || has(&rhs(&s), func) {
            continue;
        }
        let value = rhs(&s);
        for opposite in [false, true] {
            let smooth = without_jumps(c, &value, opposite)?;
            if smooth == value {
                break;
            }
            if solves(&smooth)? == Zero::ForAll
                && start.map_or(Ok(true), |start| begins(c, &smooth, x, start))?
            {
                let smooth = eq(c, func, &smooth)?;
                if !out.contains(&smooth) {
                    out.push(smooth);
                }
                continue 'solutions;
            }
        }
        match solves(&value)? {
            Zero::ForSome => return Ok(vec![relation.clone()]),
            Zero::ForAll if !out.contains(&s) => out.push(s),
            Zero::ForAll | Zero::ForNone => (),
        }
    }
    Ok(if out.is_empty() {
        vec![relation.clone()]
    } else {
        out
    })
}

/// Whether a function has the value and the slope at the start.
pub(super) fn begins(c: &Context, value: &Expr, x: &Expr, start: &Start) -> Result<bool> {
    let there = subs(c, value, x, &start.x)?;
    let slope = subs(c, &diff(c, value, x)?, x, &start.x)?;
    Ok(close(c, &there, &start.y) && close(c, &slope, &start.p))
}

/// Of the solutions, those that have the value and the slope at the start.
fn beginning(c: &Context, func: &Expr, start: &Start, found: Vec<Expr>) -> Result<Vec<Expr>> {
    let x = &func.args()[0];
    let mut out = vec![];
    for s in found {
        if lhs(&s) != *func || has(&rhs(&s), func) {
            out.push(s);
            continue;
        }
        if begins(c, &rhs(&s), x, start)? {
            out.push(s);
        }
    }
    Ok(out)
}

/// The solutions of an equation without `j.x`, for `func` of any variable.
pub(super) fn solve(
    c: &Context,
    j: &Jet,
    func: &Expr,
    k: &[Expr],
    start: Option<&Start>,
) -> Result<Vec<Expr>> {
    let x = &func.args()[0];
    let mut out: Vec<Expr> = vec![];
    let mut times: Vec<(Expr, Expr)> = vec![];
    // The integral of 1/slope: that of the opposite slope is known then.
    let mut time_of = |slope: &Expr| -> Result<Expr> {
        let opposite = neg(c, slope);
        if let Some((_, time)) = times.iter().find(|(s, _)| *s == opposite)
            && !has_integral(time)
        {
            return Ok(neg(c, time));
        }
        let inverse = div(c, &c.one(), slope);
        let hopeless = times.iter().any(|(s, _)| *s == opposite);
        let time = if hopeless {
            integral(c, &inverse, &j.y)?
        } else {
            primitive(c, &inverse, &j.y)?
        };
        times.push((slope.clone(), time.clone()));
        Ok(time)
    };
    for slope in slopes(c, j, &k[0])? {
        let Some(start) = start else {
            let time = time_of(&slope)?;
            let relation = eq(c, &c.put_back(&time, &j.y, func)?, &a2(c, x, &k[1]))?;
            for s in inverted(c, j, func, &relation, k, start)? {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
            continue;
        };
        for slope in fixed(c, &slope, &j.y, &k[0], &start.y, &start.p)? {
            let slope = tidy(c, &slope);
            let time = time_of(&slope)?;
            let begin = if has_integral(&time) {
                None
            } else {
                Some(subs(c, &time, &j.y, &start.y)?).filter(|e| !has_infinity(e))
            };
            let Some(begin) = begin else {
                let inverse = div(c, &c.one(), &slope);
                let time = integral_lim(c, &inverse, &j.y, Some(&start.y), Some(func))?;
                let relation = eq(c, &time, &sub(c, x, &start.x))?;
                if !out.contains(&relation) {
                    out.push(relation);
                }
                continue;
            };
            let right = a2(c, x, &sub(c, &begin, &start.x));
            let relation = eq(c, &c.put_back(&time, &j.y, func)?, &right)?;
            let found = inverted(c, j, func, &relation, k, Some(start))?;
            let mut found = beginning(c, func, start, found)?;
            if found.is_empty() {
                found.push(relation);
            }
            // An explicit solution is the only one near the start.
            if let Some(s) = found.iter().find(|s| lhs(s) == *func) {
                return Ok(vec![s.clone()]);
            }
            for s in found {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    Ok(out)
}

/// The solutions of an equation without `j.y`.
pub(super) fn quadrature(
    c: &Context,
    j: &Jet,
    k: &[Expr],
    start: Option<&Start>,
) -> Result<Vec<Expr>> {
    let u = unknown(c, "u", &j.x)?;
    let equation = j.at(&j.y, &u, &diff(c, &u, &j.x)?)?;
    let mut out = vec![];
    for slope in first_order(c, &expand(c, &equation)?, &u, &k[0])? {
        let left = j.at(&j.y, &slope, &diff(c, &slope, &j.x)?)?;
        if !vanishes(c, &left, &j.x) {
            continue;
        }
        let Some(start) = start else {
            out.push(a2(c, &primitive(c, &slope, &j.x)?, &k[1]));
            continue;
        };
        for slope in fixed(c, &slope, &j.x, &k[0], &start.x, &start.p)? {
            let inner = primitive(c, &slope, &j.x)?;
            let begin = subs(c, &inner, &j.x, &start.x)?;
            if has_integral(&inner) || has_infinity(&begin) {
                continue;
            }
            out.push(add(c, vec![inner, neg(c, &begin), start.y.clone()]));
        }
    }
    Ok(out)
}

/// `Integral(g(_u), (_u, v))` for `Integral(g(v), v)`, in which another
/// expression can replace `v`.
fn bound(c: &Context, e: &Expr, v: &Expr) -> Result<Expr> {
    let mut pairs = vec![];
    for node in crate::traverse::post_order(std::slice::from_ref(e)) {
        if is_integral(&node) && node.args().len() == 2 && node.args()[1].args() == [v.clone()] {
            let u = dummy(c, "u");
            let inside = xreplace(&node.args()[0], &[(v.clone(), u.clone())])?;
            pairs.push((node, integral_lim(c, &inside, &u, None, Some(v))?));
        }
    }
    xreplace(e, &pairs)
}

/// `y = x**n*v(log(x))`.
pub(super) fn scaled(
    c: &Context,
    j: &Jet,
    func: &Expr,
    k: &[Expr],
    n: &Expr,
    start: Option<&Start>,
) -> Result<Vec<Expr>> {
    let mut of = Jet::new(c, &j.e, dummy(c, "t"));
    // y' = x**(n - 1)*(n*v + v'), y'' = x**(n - 2)*(n*(n - 1)*v + (2*n - 1)*v' + v'')
    let first = a2(c, &m2(c, n, &of.y), &of.p);
    let second = add(
        c,
        vec![
            mul(c, vec![n.clone(), sub(c, n, &c.one()), of.y.clone()]),
            m2(c, &sub(c, &m2(c, &int(c, 2), n), &c.one()), &of.p),
            of.q.clone(),
        ],
    );
    of.e = expand(c, &subs(c, &j.at(&of.y, &first, &second)?, &j.x, &c.one())?)?;
    let begin = match start {
        None => None,
        Some(s) if s.x.is_zero() => return Ok(vec![]),
        Some(s) => {
            let scale = pow(c, &s.x, n);
            let y = div(c, &s.y, &scale);
            let p = sub(c, &div(c, &m2(c, &s.p, &s.x), &scale), &m2(c, n, &y));
            Some(Start {
                x: log(c, &s.x)?,
                y,
                p,
            })
        }
    };
    if let Some(begin) = &begin
        && begin.p.is_zero()
        && is_zero(c, &of.at(&begin.y, &c.zero(), &c.zero())?)
    {
        return Ok(vec![eq(c, func, &m2(c, &begin.y, &pow(c, &j.x, n)))?]);
    }
    let v = unknown(c, "v", &of.x)?;
    let time = log(c, &j.x)?;
    let mut out = vec![];
    for s in solve(c, &of, &v, k, begin.as_ref())? {
        let back = |e: &Expr, v_is: &Expr| -> Result<Expr> {
            let e = xreplace(e, &[(v.clone(), v_is.clone())])?;
            Ok(powsimp_exp_deep(c, &subs(c, &e, &of.x, &time)?))
        };
        if lhs(&s) == v && !has(&rhs(&s), &v) {
            let value = m2(c, &pow(c, &j.x, n), &back(&rhs(&s), &v)?);
            let first = diff(c, &value, &j.x)?;
            let second = diff(c, &first, &j.x)?;
            if vanishes(c, &j.at(&value, &first, &second)?, &j.x) {
                out.push(eq(c, func, &value)?);
            }
        } else {
            let ratio = div(c, func, &pow(c, &j.x, n));
            let left = bound(c, &lhs(&s), &v)?;
            out.push(eq(c, &back(&left, &ratio)?, &back(&rhs(&s), &ratio)?)?);
        }
    }
    Ok(out)
}
