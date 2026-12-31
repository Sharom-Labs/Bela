//! Equations `y' = r(x, y)` that are separable in `z`, where
//! `y = s(x)*z + h(x)`. The candidates for `s` and `h` come from the equation,
//! and are tried with numbers first.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Linear;
use super::reduce::bound;
use crate::Result;
use crate::expr::{Context, Expr, Node};
use crate::ode::reduction::{INVERSION, attempt, primitive, tidy};
use crate::ode::riccati::linearization::{numeric, sample_values};
use crate::ode::util::*;
use crate::solve::SolveFlags;

const MANY: usize = 16;

/// The factors with `x` but without `y`, and their reciprocals.
fn scales(c: &Context, l: &Linear, by_y: Option<&[Expr]>) -> Result<Vec<Expr>> {
    let x = &l.x;
    let mut out = vec![x.clone(), c.one()];
    // z' = a/s + (b - s'/s)*z + d*s*z**2 for a Riccati equation.
    if let Some([a, _, d]) = by_y
        && !a.is_zero()
    {
        out.push(powsimp(c, &sqrt(c, &tidy(c, &div(c, a, d)))));
    }
    if let Some([_, _, a, b]) = by_y
        && !a.is_zero()
    {
        out.push(tidy(c, &div(c, a, b)));
    }
    let whole = expand(c, &a2(c, &l.m, &l.n))?;
    for e in c.make_add_args(&whole).iter().chain([&l.n, &l.m]) {
        for f in c.make_mul_args(e) {
            if has(&f, x) && !has(&f, &l.y) && c.count_ops(&f) < 30 {
                out.push(f.clone());
                out.push(div(c, &c.one(), &f));
            }
        }
    }
    for n in [2, -1, -2] {
        out.push(powi(c, x, n));
    }
    for n in [1, -1] {
        out.push(exp(c, &m2(c, &int(c, n), x))?);
    }
    let mut distinct = vec![];
    for s in out {
        if !distinct.contains(&s) {
            distinct.push(s);
        }
    }
    distinct.truncate(MANY);
    Ok(distinct)
}

/// The coefficients of a polynomial in `y` of degree 2 to 6.
fn coefficients(c: &Context, r: &Expr, y: &Expr) -> Result<Option<Vec<Expr>>> {
    let mut out = vec![];
    let mut rest = r.clone();
    let mut factorial = 1;
    for n in 0..7 {
        let there = subs(c, &rest, y, &c.zero())?;
        if has_infinity(&there) {
            return Ok(None);
        }
        out.push(tidy(c, &div(c, &there, &int(c, factorial))));
        factorial *= n + 1;
        rest = tidy(c, &diff(c, &rest, y)?);
        if rest.is_zero() {
            return Ok((n > 1).then_some(out));
        }
    }
    Ok(None)
}

/// Whether `e` is a product of a function of `x` and one of `z`.
fn separates(c: &Context, e: &Expr, x: &Expr, z: &Expr) -> bool {
    let mut at = vec![(z.clone(), c.one())];
    sample_values(c, x, [e], &mut at);
    let known = at.split_off(1);
    let value = |a: i64, b: i64| {
        let mut there = known.clone();
        there.push((x.clone(), rat(c, a, 13)));
        there.push((z.clone(), rat(c, b, 17)));
        numeric(c, e, &there)
    };
    let Some(corner) = value(7, 11) else {
        return false;
    };
    let mut good = 0;
    for (a, b) in [(19, 26), (31, 5), (11, -9), (23, 41)] {
        let (Some(p), Some(q), Some(r)) = (value(a, b), value(a, 11), value(7, b)) else {
            continue;
        };
        let (left, right) = (p * corner, q * r);
        if (left - right).norm() > 1e-8 * (left.norm() + right.norm()) {
            return false;
        }
        good += 1;
    }
    good > 2
}

/// `s` and `h` where a function or a power of `(y - h)/s` occurs.
fn inner(c: &Context, l: &Linear) -> Result<Vec<[Expr; 2]>> {
    let (x, y) = (&l.x, &l.y);
    let mut out: Vec<[Expr; 2]> = vec![];
    for node in crate::traverse::post_order(&[l.m.clone(), l.n.clone()]) {
        let inside = match node.node() {
            Node::Func(_, args) if args.len() == 1 => &args[0],
            Node::Pow([base, _]) => base,
            _ => continue,
        };
        if !has(inside, x) || !has(inside, y) || out.len() == 4 {
            continue;
        }
        let factor = tidy(c, &diff(c, inside, y)?);
        if has(&factor, y) {
            continue;
        }
        let shift = neg(c, &div(c, &subs(c, inside, y, &c.zero())?, &factor));
        let change = [div(c, &c.one(), &factor), tidy(c, &shift)];
        if !out.contains(&change) {
            out.push(change);
        }
    }
    Ok(out)
}

pub(super) fn relations(c: &Context, l: &Linear, k: &Expr) -> Result<Vec<Expr>> {
    let (x, y) = (&l.x, &l.y);
    let slope = neg(c, &div(c, &l.m, &l.n));
    let by_y = attempt(INVERSION, || coefficients(c, &slope, y))?.flatten();
    let z = dummy(c, "z");
    let mut changes = inner(c, l)?;
    for s in scales(c, l, by_y.as_deref())? {
        changes.push([s.clone(), c.zero()]);
        match by_y.as_deref() {
            Some([_, b, d]) => {
                let rate = div(c, &diff(c, &s, x)?, &s);
                let shift = div(c, &sub(c, &rate, b), &m2(c, &int(c, 2), d));
                changes.push([s, tidy(c, &shift)]);
            }
            // Without the power below the highest.
            Some([.., b, d]) => {
                let degree = int(c, by_y.as_ref().map_or(0, Vec::len) as i64 - 1);
                changes.push([s, tidy(c, &neg(c, &div(c, b, &m2(c, &degree, d))))]);
            }
            _ => {}
        }
    }
    for [s, h] in changes {
        let value = a2(c, &m2(c, &s, &z), &h);
        let there = xreplace(&slope, &[(y.clone(), value.clone())])?;
        let speed = div(c, &sub(c, &there, &diff(c, &value, x)?), &s);
        if !separates(c, &speed, x, &z) {
            continue;
        }
        let found = separate(c, l, &speed, &z, &s, &h, k)?;
        if !found.is_empty() {
            return Ok(found);
        }
        bela_core::interrupt::check_work()?;
    }
    Ok(vec![])
}

fn separate(
    c: &Context,
    l: &Linear,
    speed: &Expr,
    z: &Expr,
    s: &Expr,
    h: &Expr,
    k: &Expr,
) -> Result<Vec<Expr>> {
    let x = &l.x;
    let short = |e: &Expr| -> Result<Expr> {
        let found = attempt(INVERSION, || simplify(c, e))?;
        Ok(found.unwrap_or_else(|| tidy(c, e)))
    };
    for n in [2, 3, -1] {
        let at = int(c, n);
        let by_x = short(&subs(c, speed, z, &at)?)?;
        if by_x.is_zero() || has_infinity(&by_x) || has(&by_x, z) {
            continue;
        }
        // The speed over its value at z = n is a function of z.
        let mut by_z = short(&div(c, speed, &by_x))?;
        if has(&by_z, x) {
            let Some(place) = [2, 3, 5].iter().find_map(|&p| {
                let e = subs(c, &by_z, x, &int(c, p)).ok()?;
                (!e.is_zero() && !has_infinity(&e)).then_some(e)
            }) else {
                continue;
            };
            by_z = short(&place)?;
        }
        let place = div(c, &sub(c, &l.y, h), s);
        let time = primitive(c, &div(c, &c.one(), &by_z), z)?;
        let left = if has_integral(&time) {
            bound(c, &time, z, &place)?
        } else {
            subs(c, &time, z, &place)?
        };
        if has_infinity(&left) {
            continue;
        }
        let end = primitive(c, &by_x, x)?;
        let mut out = vec![eq(c, &left, &a2(c, &end, k))?];
        // Where the speed is zero, z is constant.
        let flags = SolveFlags {
            check: false,
            ..SolveFlags::default()
        };
        let still = numer_denom(c, &together(c, &by_z)?).0;
        for at in attempt(INVERSION, || solve_list(c, &still, z, flags))?.unwrap_or_default() {
            if !has(&at, z) && !matches!(at.node(), Node::Special(_)) {
                out.push(eq(c, &l.y, &a2(c, &m2(c, s, &at), h))?);
            }
        }
        return Ok(out);
    }
    Ok(vec![])
}
