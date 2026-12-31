//! From a field to the solutions.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Field;
use crate::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::ode::reduction::{INVERSION, Jet, attempt, primitive, tidy};
use crate::ode::util::*;
use crate::solve::SolveFlags;

/// `y = scale(x)*u + shift(x)`, and the parameter `t(x)` of the group, in which
/// the equation of `u` has no `t`. Where `t = 0`, `x` is `start`.
struct Chart {
    t: Expr,
    scale: Expr,
    shift: Expr,
    start: Expr,
}

/// The solution of `dy/dt = d*x + e*y + f` with `dx/dt = a*x + c`.
fn chart(c: &Context, x: &Expr, field: &Field) -> Result<Chart> {
    let [a, _, first, d, e, f] = field;
    let over = |e: &Expr, by: &Expr| tidy(c, &div(c, e, by));
    if a.is_zero() {
        let (d, e, f) = (over(d, first), over(e, first), over(f, first));
        let (scale, shift) = if e.is_zero() {
            let square = m2(c, &m2(c, &rat(c, 1, 2), &d), &powi(c, x, 2));
            (c.one(), a2(c, &square, &m2(c, &f, x)))
        } else {
            let line = a2(c, &m2(c, &d, x), &a2(c, &div(c, &d, &e), &f));
            (exp(c, &m2(c, &e, x))?, neg(c, &div(c, &line, &e)))
        };
        return Ok(Chart {
            t: x.clone(),
            scale,
            shift,
            start: c.zero(),
        });
    }
    let (first, d, e, f) = (over(first, a), over(d, a), over(e, a), over(f, a));
    let from = a2(c, x, &first);
    let t = log(c, &from)?;
    let rest = tidy(c, &sub(c, &f, &m2(c, &d, &first)));
    let shift = if e.is_zero() {
        a2(c, &m2(c, &d, &from), &m2(c, &rest, &t))
    } else if e.is_one() {
        sub(c, &mul(c, vec![d, from.clone(), t.clone()]), &rest)
    } else {
        let line = m2(c, &div(c, &d, &sub(c, &c.one(), &e)), &from);
        sub(c, &line, &div(c, &rest, &e))
    };
    Ok(Chart {
        t,
        scale: pow(c, &from, &e),
        shift,
        start: sub(c, &c.one(), &first),
    })
}

/// The solutions as relations of `j.x` and `j.y`, or with `j.y` alone on the
/// left side where that is easy.
pub(super) fn relations(c: &Context, j: &Jet, field: &Field, k: &Expr) -> Result<Vec<Expr>> {
    let x = &j.x;
    let chart = chart(c, x, field)?;
    let (u, w) = (dummy(c, "u"), dummy(c, "w"));
    let value = a2(c, &m2(c, &chart.scale, &u), &chart.shift);
    let slope = add(
        c,
        vec![
            diff(c, &value, x)?,
            mul(
                c,
                vec![chart.scale.clone(), diff(c, &chart.t, x)?, w.clone()],
            ),
        ],
    );
    let at_start = |e: &Expr| subs(c, e, x, &chart.start);
    let (value, slope) = (at_start(&value)?, at_start(&slope)?);
    let pairs = [
        (j.p.clone(), slope),
        (j.y.clone(), value),
        (x.clone(), chart.start.clone()),
    ];
    let reduced = numer_denom(c, &together(c, &xreplace(&j.e, &pairs)?)?).0;
    let reduced = attempt(INVERSION, || expand(c, &reduced))?.unwrap_or(reduced);
    let place = div(c, &sub(c, &j.y, &chart.shift), &chart.scale);
    let end = a2(c, &chart.t, k);
    let slope = pairs[0].1.clone();
    separated(c, j, &reduced, &slope, &u, &w, &place, &end, |at| {
        eq(c, &j.y, &a2(c, &m2(c, &chart.scale, at), &chart.shift))
    })
}

/// The same for `d/dx` and `d/dy` in `(a*X - d*Y)*d/dx + (d*X + a*Y)*d/dy`,
/// where `X` and `Y` are the distances from a point: in polar coordinates `r`
/// and `t`, `u = r*exp(-t*a/d)` is an invariant.
pub(super) fn around(c: &Context, j: &Jet, field: &Field, k: &Expr) -> Result<Vec<Expr>> {
    let [a, _, first, d, _, second] = field;
    let size = a2(c, &powi(c, a, 2), &powi(c, d, 2));
    let (ac, df) = (m2(c, a, first), m2(c, d, second));
    let (dc, af) = (m2(c, d, first), m2(c, a, second));
    let x0 = tidy(c, &neg(c, &div(c, &a2(c, &ac, &df), &size)));
    let y0 = tidy(c, &div(c, &sub(c, &dc, &af), &size));
    let rate = tidy(c, &div(c, a, d));
    let u = c.dummy(Some("u"), &[(crate::assume::Fact::Positive, true)], None)?;
    let w = dummy(c, "w");
    let pairs = [
        (j.p.clone(), div(c, &u, &a2(c, &w, &m2(c, &rate, &u)))),
        (j.x.clone(), a2(c, &x0, &u)),
        (j.y.clone(), y0.clone()),
    ];
    let reduced = numer_denom(c, &together(c, &xreplace(&j.e, &pairs)?)?).0;
    let reduced = attempt(INVERSION, || expand(c, &reduced))?.unwrap_or(reduced);
    let (x, y) = (sub(c, &j.x, &x0), sub(c, &j.y, &y0));
    let square = a2(c, &powi(c, &x, 2), &powi(c, &y, 2));
    let angle = f1(c, Func::Atan, &div(c, &y, &x))?;
    let turned = exp(c, &neg(c, &m2(c, &rate, &angle)))?;
    let place = m2(c, &sqrt(c, &square), &turned);
    let end = a2(c, &angle, k);
    separated(c, j, &reduced, &w, &u, &w, &place, &end, |at| {
        eq(c, &square, &powi(c, &div(c, at, &turned), 2))
    })
}

/// The solutions of `reduced(u, w = du/dt) = 0`, where `slope` is `w` or the
/// slope of `y`, `place` is `u(x, y)` and
/// `end` is `t` with the constant. `still` gives the curve with a constant `u`.
#[allow(clippy::too_many_arguments)]
fn separated(
    c: &Context,
    j: &Jet,
    reduced: &Expr,
    slope: &Expr,
    u: &Expr,
    w: &Expr,
    place: &Expr,
    end: &Expr,
    still: impl Fn(&Expr) -> Result<Expr>,
) -> Result<Vec<Expr>> {
    if [&j.x, &j.y, &j.p].iter().any(|s| has(reduced, s)) || !has(reduced, w) {
        return Ok(vec![]);
    }
    let flags = || SolveFlags {
        check: false,
        any_branch: true,
        ..SolveFlags::default()
    };
    let speeds = attempt(INVERSION, || solve_list(c, reduced, w, flags()))?.unwrap_or_default();
    if speeds.len() > 4 {
        return Ok(vec![]);
    }
    let by_speed = if speeds.iter().any(|s| has_root(s, u)) {
        time_by_slope(c, reduced, slope, u, w)?
    } else {
        None
    };
    let mut out = vec![];
    for speed in speeds {
        if speed.is_zero() || has(&speed, w) {
            continue;
        }
        let speed = tidy(c, &speed);
        let time = match &by_speed {
            Some(time) if has_root(&speed, u) => subs(c, time, w, &speed)?,
            _ => primitive(c, &div(c, &c.one(), &speed), u)?,
        };
        let left = if has_integral(&time) {
            bound(c, &time, u, place)?
        } else {
            subs(c, &time, u, place)?
        };
        if !has_infinity(&left) {
            out.push(eq(c, &left, end)?);
        }
    }
    if out.is_empty() {
        return Ok(out);
    }
    // The curves that the group leaves as they are, which a division by the
    // speed loses.
    let at_rest = subs(c, reduced, w, &c.zero())?;
    if has(&at_rest, u)
        && let Some(points) = attempt(INVERSION, || solve_list(c, &at_rest, u, flags()))?
        && points.len() <= 4
    {
        for at in points.iter().filter(|at| !has(at, u) && !has_infinity(at)) {
            out.push(still(at)?);
        }
    }
    Ok(out)
}

/// `f(x, y, k*g(x)/h(y)) = 0`, solved for `y` if possible.
pub(super) fn lines(c: &Context, j: &Jet, [g, h]: &[Expr; 2], k: &Expr) -> Result<Vec<Expr>> {
    let slope = div(c, &m2(c, k, g), h);
    let family = xreplace(&j.e, &[(j.p.clone(), slope)])?;
    let family = numer_denom(c, &together(c, &family)?).0;
    let solve = || solve_list(c, &family, &j.y, unchecked());
    let mut out = vec![];
    for line in attempt(INVERSION, solve)?.unwrap_or_default() {
        if !has(&line, &j.y) {
            out.push(eq(c, &j.y, &line)?);
        }
    }
    if out.is_empty() {
        out.push(eq(c, &expand(c, &family)?, &c.zero())?);
    }
    Ok(out)
}

fn unchecked() -> SolveFlags {
    SolveFlags {
        check: false,
        ..SolveFlags::default()
    }
}

/// The envelope of the lines `f(x, y, k) = 0`, where `f` has a double root `k`,
/// for a quadratic `f`, or one that is `a + b*sqrt(r)` with quadratic
/// `a**2 - b**2*r`.
pub(super) fn envelope(c: &Context, j: &Jet) -> Result<Vec<Expr>> {
    let k = dummy(c, "k");
    let mut family = expand(c, &xreplace(&j.e, &[(j.p.clone(), k.clone())])?)?;
    let is_root = |e: &Expr| {
        matches!(e.node(), Node::Pow([_, p])
            if crate::assume::facts(p).integer() == Some(false) && (has(e, &k) || has(e, &j.y)))
    };
    let roots = atoms_where(&family, is_root);
    if let [root] = roots.iter().collect::<Vec<_>>()[..] {
        let Node::Pow([under, power]) = root.node() else {
            return Ok(vec![]);
        };
        if *power != rat(c, 1, 2) {
            return Ok(vec![]);
        }
        let s = dummy(c, "s");
        let there = xreplace(&family, &[(root.clone(), s.clone())])?;
        let factor = diff(c, &there, &s)?;
        if has(&factor, &s) {
            return Ok(vec![]);
        }
        let rest = subs(c, &there, &s, &c.zero())?;
        let square = m2(c, &powi(c, &factor, 2), under);
        family = expand(c, &sub(c, &powi(c, &rest, 2), &square))?;
    }
    let second = expand(c, &diffn(c, &family, &k, 2)?)?;
    if has(&second, &k) || second.is_zero() {
        return Ok(vec![]);
    }
    let first = subs(c, &diff(c, &family, &k)?, &k, &c.zero())?;
    let rest = subs(c, &family, &k, &c.zero())?;
    let twice = mul(c, vec![int(c, 2), second, rest]);
    let discriminant = expand(c, &sub(c, &powi(c, &first, 2), &twice))?;
    let solve = || solve_list(c, &discriminant, &j.y, unchecked());
    let mut out = vec![];
    for value in attempt(INVERSION, solve)?.unwrap_or_default() {
        if !has(&value, &j.y) && !has_infinity(&value) {
            out.push(eq(c, &j.y, &value)?);
        }
    }
    Ok(out)
}

/// The same from the lines `y = g(x, k)`, for other families.
pub(super) fn envelope_of(c: &Context, j: &Jet, lines: &[Expr], k: &Expr) -> Result<Vec<Expr>> {
    let mut out = vec![];
    for line in lines.iter().filter(|e| lhs(e) == j.y).map(rhs) {
        let touching = diff(c, &line, k)?;
        let solve = || solve_list(c, &touching, k, unchecked());
        for at in attempt(INVERSION, solve)?.unwrap_or_default() {
            let value = tidy(c, &subs(c, &line, k, &at)?);
            let short = attempt(INVERSION, || simplify(c, &value))?;
            let value = short.unwrap_or(value);
            if !has(&value, k) && !has_infinity(&value) {
                out.push(eq(c, &j.y, &value)?);
            }
        }
    }
    Ok(out)
}

fn has_root(e: &Expr, u: &Expr) -> bool {
    has_where(e, |n| match n.node() {
        Node::Pow([base, p]) => has(base, u) && crate::assume::facts(p).integer() != Some(true),
        _ => false,
    })
}

/// The integral of `1/w` over `u` as a function of `w`, if the equation gives
/// `u` as a function of `w` or of the slope: no root is integrated then.
fn time_by_slope(
    c: &Context,
    reduced: &Expr,
    slope: &Expr,
    u: &Expr,
    w: &Expr,
) -> Result<Option<Expr>> {
    let factor = diff(c, slope, w)?;
    for slope in [w, slope] {
        let q = dummy(c, "q");
        let speed = if slope == w {
            q.clone()
        } else {
            div(c, &sub(c, &q, &subs(c, slope, w, &c.zero())?), &factor)
        };
        let whole = expand(c, &xreplace(reduced, &[(w.clone(), speed.clone())])?)?;
        let by = expand(c, &diff(c, &whole, u)?)?;
        if by.is_zero() || has(&by, u) {
            continue;
        }
        let place = neg(c, &div(c, &subs(c, &whole, u, &c.zero())?, &by));
        let speed = xreplace(&speed, &[(u.clone(), place.clone())])?;
        let rate = tidy(c, &div(c, &diff(c, &place, &q)?, &speed));
        let time = primitive(c, &rate, &q)?;
        if !has_integral(&time) && !has_infinity(&time) {
            return Ok(Some(subs(c, &time, &q, slope)?));
        }
    }
    Ok(None)
}

/// `Integral(g(_u), (_u, place))` for `Integral(g(u), u)`.
pub(super) fn bound(c: &Context, e: &Expr, u: &Expr, place: &Expr) -> Result<Expr> {
    let mut pairs = vec![];
    for node in crate::traverse::post_order(std::slice::from_ref(e)) {
        if is_integral(&node) && node.args().len() == 2 && node.args()[1].args() == [u.clone()] {
            let v = dummy(c, "u");
            let inside = xreplace(&node.args()[0], &[(u.clone(), v.clone())])?;
            pairs.push((node, integral_lim(c, &inside, &v, None, Some(place))?));
        }
    }
    subs(c, &xreplace(e, &pairs)?, u, place)
}
