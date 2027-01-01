//! `v' = a*v**2 + b*v + d` with one solution that the form of the equation
//! shows: then the others follow from a linear equation.

use bela_core::{Context, Expr, Func, Node, Result};
use bela_ode::ode::util::*;

use crate::algebra::{antiderivative, exponential, root};
use crate::check::vanishes;
use crate::exact::is_zero;

/// A function of `t` and `v` that is constant along the solutions.
pub fn riccati(
    c: &Context,
    rate: &Expr,
    t: &Expr,
    v: &Expr,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    let rate = expand(c, rate)?;
    let Some([_, b, a]) = quadratic(c, &rate, v)? else {
        return Ok(None);
    };
    if a.is_zero() {
        return Ok(None);
    }
    for known in candidates(c, &rate, t, v)? {
        let rest = sub(c, &diff(c, &known, t)?, &subs(c, &rate, v, &known)?);
        if !is_zero(c, &rest)? && !vanishes(c, &rest)? {
            continue;
        }
        // w = 1/(v - known) has w' = -(2*a*known + b)*w - a
        let p = a2(c, &mul(c, vec![int(c, 2), a.clone(), known.clone()]), &b);
        let p = powsimp(c, &expand(c, &p)?);
        let growth = exponential(c, &antiderivative(c, &p, t, constants)?)?;
        let rest = antiderivative(c, &powsimp(c, &m2(c, &a, &growth)), t, constants)?;
        return Ok(Some(a2(c, &div(c, &growth, &sub(c, v, &known)), &rest)));
    }
    Ok(None)
}

/// The coefficients of a polynomial of the second degree at most.
fn quadratic(c: &Context, e: &Expr, v: &Expr) -> Result<Option<[Expr; 3]>> {
    let first = expand(c, &diff(c, e, v)?)?;
    let second = expand(c, &diff(c, &first, v)?)?;
    if has(&second, v) {
        return Ok(None);
    }
    let zero = c.zero();
    Ok(Some([
        subs(c, e, v, &zero)?,
        subs(c, &first, v, &zero)?,
        div(c, &second, &int(c, 2)),
    ]))
}

/// The roots in `v` of what multiplies one of the functions of `t` in the
/// rate, such as `acot(t)**n` or `f(t)`: a solution that holds for any such
/// function makes that part zero.
fn candidates(c: &Context, rate: &Expr, t: &Expr, v: &Expr) -> Result<Vec<Expr>> {
    let all = c.make_add_args(rate);
    let mut factors: Vec<Expr> = vec![];
    for term in &all {
        for f in c.make_mul_args(term) {
            if f != *t && has(&f, t) && !has(&f, v) && is_special(&f, t) && !factors.contains(&f) {
                factors.push(f);
            }
        }
    }
    let mut out: Vec<Expr> = vec![];
    for f in factors.iter().take(12) {
        let part = all
            .iter()
            .filter(|e| c.make_mul_args(e).contains(f))
            .map(|e| div(c, e, f))
            .collect();
        let Some(k) = quadratic(c, &expand(c, &add(c, part))?, v)? else {
            continue;
        };
        for r in roots(c, &k)? {
            if !has_infinity(&r) && !out.contains(&r) {
                out.push(r);
            }
        }
    }
    Ok(out)
}

/// Not a rational power of `t`.
fn is_special(e: &Expr, t: &Expr) -> bool {
    match e.node() {
        Node::Pow([b, p]) => b != t || !is_rational_lit(p),
        Node::Func(..) | Node::Apply(..) => true,
        _ => is_func(e, Func::Exp),
    }
}

fn roots(c: &Context, [low, middle, high]: &[Expr; 3]) -> Result<Vec<Expr>> {
    let plain = |e: &Expr| -> Result<Expr> { Ok(powsimp(c, &expand(c, e)?)) };
    if high.is_zero() {
        return if middle.is_zero() {
            Ok(vec![])
        } else {
            Ok(vec![plain(&neg(c, &div(c, low, middle)))?])
        };
    }
    let four = mul(c, vec![int(c, 4), high.clone(), low.clone()]);
    let inside = factor(
        c,
        &powsimp(c, &expand(c, &sub(c, &powi(c, middle, 2), &four))?),
    )?;
    // Either sign is tried: the branch does not matter.
    let r = c.powdenest_opts(&root(c, &inside), true, false)?;
    let twice = m2(c, &int(c, 2), high);
    Ok(vec![
        plain(&div(c, &sub(c, &r, middle), &twice))?,
        plain(&neg(c, &div(c, &a2(c, &r, middle), &twice)))?,
    ])
}
