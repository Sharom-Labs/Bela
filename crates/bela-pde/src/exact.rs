//! Put a solution into its equation with symbols, and let all terms cancel.

use bela_core::hash::ExprMap;
use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;

use crate::algebra::terms;
use crate::problem::Problem;
use crate::work::within;

/// The most operations of an equation with the solution put in.
const LARGE: i64 = 4000;
/// The most for `simplify`.
const SHORT: i64 = 250;
/// The most work to decide whether an expression is zero.
const WORK: u64 = 3_000_000;
/// The highest degree of a polynomial for an arbitrary function.
const DEGREE: usize = 10;

/// Whether the terms of the equation cancel for the solution `u`. The
/// functions of the equation stay as they are. An arbitrary function is a
/// polynomial with symbols as coefficients. Its degree is the order of the
/// highest derivative that can occur, so its derivatives at a point have any
/// values. An integral of one that is left decides nothing.
pub fn cancels(c: &Context, problem: &Problem, u: &Expr) -> Result<bool> {
    let degree = problem.order()
        + derivatives(u)
            .iter()
            .map(|d| variables(d).len())
            .sum::<usize>();
    if degree > DEGREE {
        return Ok(false);
    }
    let (u, coefficients) = polynomials(c, problem, u, degree)?;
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
    let rest = xreplace(&problem.form, &names)?;
    if c.count_ops(&rest) > LARGE {
        return Ok(false);
    }
    let Some(rest) = within(WORK, || expand(c, &rest))? else {
        return Ok(false);
    };
    let rest = rest?;
    if atoms_where(&rest, is_integral)
        .iter()
        .any(|e| coefficients.iter().any(|k| has(e, k)))
    {
        return Ok(false);
    }
    is_zero(c, &rest)
}

/// Whether an expression is zero by expansion, or by `simplify` if short.
/// `false` too where that takes too much work.
pub fn is_zero(c: &Context, e: &Expr) -> Result<bool> {
    within(WORK, || cancels_out(c, e))?.unwrap_or(Ok(false))
}

fn cancels_out(c: &Context, e: &Expr) -> Result<bool> {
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

/// The expression with polynomials for the arbitrary functions, and the
/// coefficients of these.
fn polynomials(
    c: &Context,
    problem: &Problem,
    u: &Expr,
    degree: usize,
) -> Result<(Expr, Vec<Expr>)> {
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
            for (i, m) in monomials(c, call.args(), degree).iter().enumerate() {
                let key = symbol(c, &format!("{}_{i}", sstr(&head_name(c, &call))));
                let k = symbols.entry(key).or_insert_with(|| dummy(c, "K")).clone();
                sum.push(m2(c, &k, m));
            }
            names.push((call, add(c, sum)));
        }
        e = xreplace(&e, &names)?;
    }
    if !derivatives(&e).is_empty() {
        e = doit(c, &e)?;
    }
    Ok((e, symbols.into_values().collect()))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn read(c: &Context, text: &str) -> Expr {
        bela_parsing::sympy::parse_expr(c, text).unwrap_or_else(|_| panic!("cannot read {text}"))
    }

    #[test]
    fn derivatives_of_arbitrary_functions_have_any_value() {
        bela_engine::install_all();
        let c = Context::new();
        let wave = "Derivative(u(x, y), x, x) - Derivative(u(x, y), y, y)";
        let problem = Problem::new(&c, &read(&c, wave), &read(&c, "u(x, y)"))
            .expect("no error")
            .expect("a problem");
        let (second, s) = (read(&c, "Derivative(F(s), s, s)"), c.symbol("s"));
        let second = |at: &str| {
            c.subs_node(&second, std::slice::from_ref(&s), &[read(&c, at)])
                .expect("a derivative at a point")
        };
        // F'' of a wave is a wave; of x**2*y it is none, as F = s**3 shows:
        // 6*x**2*y has the second derivatives 12*y and 0.
        assert!(cancels(&c, &problem, &second("x + y")).expect("a decision"));
        assert!(!cancels(&c, &problem, &second("x**2*y")).expect("a decision"));
    }

    #[test]
    fn a_large_power_is_left_undecided() {
        bela_engine::install_all();
        let c = Context::new();
        let e = read(&c, "(x + y + z + a + b + k + 1)**90 - x");
        assert!(!is_zero(&c, &e).expect("a decision"));
    }
}
