//! Riccati equations with a particular solution that can be read from them: with
//! `tan(x)**n` or `log(x)**n` for example in some of its terms, the sum of
//! these is zero by itself.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Linear;
use super::find::independent;
use crate::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::ode::reduction::{INVERSION, attempt, primitive, tidy, vanishes};
use crate::ode::util::*;
use crate::solve::SolveFlags;

/// So many candidates are tried.
const MANY: usize = 24;

/// Whether `e` is a function of `x` that is no power with a whole exponent.
fn is_opaque(e: &Expr, x: &Expr) -> bool {
    has(e, x)
        && match e.node() {
            Node::Symbol(_) => false,
            Node::Pow([base, p]) => {
                crate::assume::facts(p).integer() != Some(true) || is_opaque(base, x)
            }
            Node::Add(_) => false,
            _ => true,
        }
}

/// The sums of the terms with the same opaque factors.
fn groups(c: &Context, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
    let mut out: Vec<(Expr, Vec<Expr>)> = vec![];
    for term in c.make_add_args(&expand(c, e)?) {
        let (opaque, rest): (Vec<_>, Vec<_>) = c
            .make_mul_args(&term)
            .into_iter()
            .partition(|f| is_opaque(f, x));
        let (opaque, rest) = (mul(c, opaque), mul(c, rest));
        match out.iter_mut().find(|(key, _)| *key == opaque) {
            Some(part) => part.1.push(rest),
            None => out.push((opaque, vec![rest])),
        }
    }
    Ok(out.into_iter().map(|(_, sum)| add(c, sum)).collect())
}

/// `y` and its slope in `y' = b0 + b1*y + b2*y**2`. An integral stands for any
/// number.
fn fits(c: &Context, x: &Expr, [b0, b1, b2]: &[Expr; 3], y: &Expr) -> Result<bool> {
    let slope = add(c, vec![b0.clone(), m2(c, b1, y), m2(c, b2, &powi(c, y, 2))]);
    let mut left = sub(c, &diff(c, y, x)?, &slope);
    while let Some(node) = crate::traverse::post_order(std::slice::from_ref(&left))
        .into_iter()
        .find(|n| is_kind(n, Compound::Integral))
    {
        left = xreplace(&left, &[(node, dummy(c, "i"))])?;
    }
    Ok(vanishes(c, &left, x))
}

/// The general solution `y = p + 1/u`, where the equation of `u` is linear, and
/// `p`, which it leaves out.
pub(super) fn solutions(c: &Context, l: &Linear, func: &Expr, k: &Expr) -> Result<Vec<Expr>> {
    let (x, y) = (&l.x, &l.y);
    let zero = c.zero();
    let mut coefficients = vec![];
    let mut rest = neg(c, &div(c, &l.m, &l.n));
    for n in 0..3 {
        let there = subs(c, &rest, y, &zero)?;
        if has_infinity(&there) {
            return Ok(vec![]);
        }
        coefficients.push(if n == 2 {
            tidy(c, &div(c, &there, &int(c, 2)))
        } else {
            tidy(c, &there)
        });
        rest = tidy(c, &diff(c, &rest, y)?);
    }
    let b: [Expr; 3] = coefficients.try_into().unwrap_or_else(|_| unreachable!());
    if !rest.is_zero() || b[2].is_zero() || b[0].is_zero() {
        return Ok(vec![]);
    }
    let mut tried: Vec<Expr> = vec![];
    for p in candidates(c, l, &b)? {
        if has(&p, y) || has_infinity(&p) || tried.contains(&p) || tried.len() > MANY {
            continue;
        }
        tried.push(p.clone());
        if !fits(c, x, &b, &p)? {
            continue;
        }
        let twice = mul(c, vec![int(c, 2), b[2].clone(), p.clone()]);
        let rate = tidy(c, &a2(c, &b[1], &twice));
        let growth = exp(c, &primitive(c, &rate, x)?)?;
        let below = primitive(c, &powsimp(c, &m2(c, &b[2], &growth)), x)?;
        let value = a2(c, &p, &div(c, &growth, &sub(c, k, &below)));
        if fits(c, x, &b, &value)? {
            return Ok(vec![eq(c, func, &value)?, eq(c, func, &p)?]);
        }
    }
    Ok(vec![])
}

fn roots(c: &Context, e: &Expr, of: &Expr) -> Result<Vec<Expr>> {
    let flags = SolveFlags {
        check: false,
        ..SolveFlags::default()
    };
    let found = attempt(INVERSION, || solve_list(c, e, of, flags))?;
    Ok(found.unwrap_or_default())
}

/// What could be a particular solution of `y' = b0 + b1*y + b2*y**2`.
fn candidates(c: &Context, l: &Linear, b: &[Expr; 3]) -> Result<Vec<Expr>> {
    let (x, y) = (&l.x, &l.y);
    let mut out = vec![];
    let whole = numer_denom(c, &together(c, &l.m)?).0;
    let parts = attempt(INVERSION, || groups(c, &whole, x))?.unwrap_or_default();
    if (2..=6).contains(&parts.len()) {
        for part in parts.iter().filter(|p| has(p, y)) {
            out.extend(roots(c, part, y)?);
        }
    }
    // With b1 = 0, the logarithmic derivative of g where g'' = -b0*b2*g.
    for g in c.make_mul_args(&l.n).iter().filter(|g| has(g, x)) {
        let rate = div(c, &diff(c, g, x)?, g);
        out.push(neg(c, &div(c, &rate, &b[2])));
    }
    // A function of the equation times a constant.
    let mut functions: Vec<Expr> = vec![];
    for node in crate::traverse::post_order(b) {
        let Node::Func(f, args) = node.node() else {
            continue;
        };
        if !has(&node, x) || args.len() != 1 {
            continue;
        }
        let related: &[Func] = match f {
            Func::Sin | Func::Cos | Func::Tan | Func::Cot => {
                &[Func::Tan, Func::Cot, Func::Cos, Func::Sin]
            }
            Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth => {
                &[Func::Tanh, Func::Coth, Func::Cosh, Func::Sinh]
            }
            _ => &[],
        };
        for &g in related {
            let e = f1(c, g, &args[0])?;
            if !functions.contains(&e) {
                functions.push(e);
            }
        }
    }
    functions.truncate(8);
    let k = dummy(c, "k");
    for f in functions {
        let value = m2(c, &k, &f);
        let square = m2(c, &b[2], &powi(c, &value, 2));
        let slope = add(c, vec![b[0].clone(), m2(c, &b[1], &value), square]);
        let left = expand(c, &sub(c, &diff(c, &value, x)?, &slope))?;
        for part in independent(c, &left, &[x])? {
            for at in roots(c, &part, &k)?.iter().filter(|at| !at.is_zero()) {
                out.push(m2(c, at, &f));
            }
        }
    }
    Ok(out)
}
