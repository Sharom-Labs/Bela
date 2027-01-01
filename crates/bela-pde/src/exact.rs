//! Put a solution into its equation with symbols, and let all terms cancel.

use bela_core::hash::ExprMap;
use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;

use crate::algebra::terms;
use crate::problem::Problem;

/// The most operations of an equation with the solution put in.
const LARGE: i64 = 4000;
/// The most for `simplify`.
const SHORT: i64 = 250;

/// Whether the terms of the equation cancel for the solution `u`. The
/// functions of the equation stay as they are. An arbitrary function is a
/// polynomial with symbols as coefficients, of the order of the equation: in
/// a linear equation that decides for all functions.
pub fn cancels(c: &Context, problem: &Problem, u: &Expr) -> Result<bool> {
    let u = polynomials(c, problem, u)?;
    let mut names = vec![(problem.value.clone(), u.clone())];
    for (by, name) in &problem.derivatives {
        let mut d = u.clone();
        for v in by {
            d = diff(c, &d, v)?;
            if c.count_ops(&d) > LARGE {
                return Ok(false);
            }
        }
        names.push((name.clone(), d));
    }
    is_zero(c, &xreplace(&problem.form, &names)?)
}

/// Whether an expression is zero by expansion, or by `simplify` if short.
pub fn is_zero(c: &Context, e: &Expr) -> Result<bool> {
    if c.count_ops(e) > LARGE || has_infinity(e) {
        return Ok(false);
    }
    let e = outside(c, &expand(c, e)?)?;
    if e.is_zero() {
        return Ok(true);
    }
    let whole = powsimp(c, &e);
    let whole = expand(c, &numer_denom(c, &together(c, &whole)?).0)?;
    if whole.is_zero() || powsimp(c, &whole).is_zero() {
        return Ok(true);
    }
    Ok(c.count_ops(&e) <= SHORT && simplify(c, &e)?.is_zero())
}

fn polynomials(c: &Context, problem: &Problem, u: &Expr) -> Result<Expr> {
    let known: Vec<String> = applied_undefs(&problem.equation)
        .iter()
        .filter_map(head)
        .map(|h| h.name().to_string())
        .collect();
    let mut symbols: ExprMap<Expr> = ExprMap::default();
    let mut e = u.clone();
    for _ in 0..8 {
        let mut calls = applied_undefs(&e);
        calls.retain(|f| {
            head(f).is_some_and(|h| !known.iter().any(|k| *k == h.name()))
                && f.args().iter().all(|a| {
                    applied_undefs(a)
                        .iter()
                        .filter_map(head)
                        .all(|h| known.iter().any(|k| *k == h.name()))
                })
        });
        if calls.is_empty() {
            break;
        }
        let mut names = vec![];
        for call in calls {
            let mut sum = vec![];
            for (i, m) in monomials(c, call.args(), problem.order())
                .iter()
                .enumerate()
            {
                let key = symbol(c, &format!("{}_{i}", sstr(&head_name(c, &call))));
                let k = symbols.entry(key).or_insert_with(|| dummy(c, "K")).clone();
                sum.push(m2(c, &k, m));
            }
            names.push((call, add(c, sum)));
        }
        e = xreplace(&e, &names)?;
    }
    if derivatives(&e).is_empty() {
        Ok(e)
    } else {
        doit(c, &e)
    }
}

fn head_name(c: &Context, call: &Expr) -> Expr {
    let name = head(call).map(|h| h.name().to_string()).unwrap_or_default();
    symbol(c, &name)
}

/// The products of the arguments up to the degree.
fn monomials(c: &Context, args: &[Expr], degree: usize) -> Vec<Expr> {
    let mut all = vec![(c.one(), 0)];
    for a in args {
        let mut next = vec![];
        for (m, d) in &all {
            for k in 0..=degree - d {
                next.push((m2(c, m, &powi(c, a, k as i64)), d + k));
            }
        }
        all = next;
    }
    all.into_iter().map(|(m, _)| m).collect()
}

/// Sums and constant factors out of the integrals.
fn outside(c: &Context, e: &Expr) -> Result<Expr> {
    let found = atoms_where(e, is_integral);
    let mut names = vec![];
    for whole in found
        .iter()
        .filter(|e| !found.iter().any(|o| o != *e && has(o, e)))
    {
        let [body, limits] = whole.args() else {
            continue;
        };
        let s = limits.args()[0].clone();
        let mut parts = vec![];
        for t in terms(c, &expand(c, body)?) {
            let (k, inner) = as_independent(c, &t, std::slice::from_ref(&s), Some(false));
            if limits.args().len() == 1 && has(&k, &s) {
                return Ok(e.clone());
            }
            let inner = c.rebuild(whole.node(), vec![powsimp(c, &inner), limits.clone()])?;
            parts.push(m2(c, &k, &inner));
        }
        let new = add(c, parts);
        if new != *whole {
            names.push((whole.clone(), new));
        }
    }
    if names.is_empty() {
        Ok(e.clone())
    } else {
        expand(c, &xreplace(e, &names)?)
    }
}
