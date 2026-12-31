//! The standard forms with a complete integral by quadrature.

use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;

use super::Equation;
use crate::algebra::{antiderivative, exponential, is_even, isolate, ratio};
use crate::check::Candidate;

/// The solutions of `form = 0` for `x`, all branches.
pub(super) fn branches(c: &Context, form: &Expr, x: &Expr) -> Result<Vec<Expr>> {
    let numerator = numer_denom(c, &together(c, form)?).0;
    let flags = bela_core::ext::solve::SolveFlags {
        check: false,
        ..Default::default()
    };
    let mut out = solve_for(c, &numerator, x, flags).unwrap_or_default();
    out.retain(|r| !has(r, x) && !has_infinity(r));
    Ok(out)
}

fn free_of(e: &Expr, all: &[Expr]) -> bool {
    !all.iter().any(|x| has(e, x))
}

/// `f(p) = 0`: `u` is linear.
pub(super) fn slopes_only(c: &Context, e: &Equation) -> Result<Vec<Candidate>> {
    if has(&e.form, &e.value) || !free_of(&e.form, &e.variables) {
        return Ok(vec![]);
    }
    let n = e.variables.len();
    let mut best: Option<(usize, Vec<Expr>)> = None;
    for j in (0..n).rev() {
        if !has(&e.form, &e.slopes[j]) {
            continue;
        }
        // The other slopes are the constants, in order.
        let mut names = vec![];
        for (i, p) in e.slopes.iter().enumerate().filter(|(i, _)| *i != j) {
            names.push((p.clone(), e.constants[i - usize::from(i > j)].clone()));
        }
        let found = branches(c, &c.subs_dict(&e.form, &names)?, &e.slopes[j])?;
        if !found.is_empty() && best.as_ref().is_none_or(|(_, b)| found.len() < b.len()) {
            best = Some((j, found));
        }
    }
    let Some((j, found)) = best else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for slope in found {
        let mut parts = vec![e.constants[n - 1].clone()];
        for (i, x) in e.variables.iter().enumerate() {
            let k = if i == j {
                slope.clone()
            } else {
                e.constants[i - usize::from(i > j)].clone()
            };
            parts.push(m2(c, &k, x));
        }
        out.push(Candidate::Explicit(add(c, parts)));
    }
    Ok(out)
}

/// `u = x*p + y*q + g(p, q)`: the slopes are the constants.
pub(super) fn clairaut(c: &Context, e: &Equation) -> Result<Vec<Candidate>> {
    if !has(&e.form, &e.value) || free_of(&e.form, &e.variables) {
        return Ok(vec![]);
    }
    let plane = add(
        c,
        e.variables
            .iter()
            .zip(&e.slopes)
            .map(|(x, p)| m2(c, x, p))
            .collect(),
    );
    let form = subs(c, &e.form, &e.value, &a2(c, &e.value, &plane))?;
    let mut form = expand(c, &form)?;
    if !free_of(&form, &e.variables) {
        form = simplify(c, &form)?;
    }
    if !free_of(&form, &e.variables) || !has(&form, &e.value) {
        return Ok(vec![]);
    }
    let names: Vec<(Expr, Expr)> = e.slopes.iter().cloned().zip(e.constants.clone()).collect();
    let plane = c.subs_dict(&plane, &names)?;
    let found = branches(c, &c.subs_dict(&form, &names)?, &e.value)?;
    Ok(found
        .iter()
        .map(|g| Candidate::Explicit(a2(c, &plane, g)))
        .collect())
}

/// `X(x, p) = Y(y, q)`, as it stands or as a ratio of two terms: both are
/// the constant.
pub(super) fn separated(c: &Context, e: &Equation) -> Result<Vec<Candidate>> {
    separated_by(c, e, &e.constants[0])
}

/// The same with the constant's opposite, for roots of it.
pub(super) fn separated_below(c: &Context, e: &Equation) -> Result<Vec<Candidate>> {
    separated_by(c, e, &neg(c, &e.constants[0]))
}

fn separated_by(c: &Context, e: &Equation, k: &Expr) -> Result<Vec<Candidate>> {
    let ([x, y], [p, q]) = (e.variables.as_slice(), e.slopes.as_slice()) else {
        return Ok(vec![]);
    };
    if has(&e.form, &e.value) {
        return Ok(vec![]);
    }
    let (left, right) = (vec![x.clone(), p.clone()], vec![y.clone(), q.clone()]);
    let numerator = expand(c, &numer_denom(c, &together(c, &e.form)?).0)?;
    let mut splits: Vec<(Expr, Expr)> = vec![];
    for form in [expand(c, &e.form)?, numerator] {
        let terms = c.make_add_args(&form);
        // Common factors of the terms go into the ratio.
        for scale in std::iter::once(c.one()).chain(divisors(c, &terms)) {
            let mut parts = [vec![], vec![]];
            for t in &terms {
                let t = expand(c, &div(c, t, &scale))?;
                match (free_of(&t, &left), free_of(&t, &right)) {
                    (_, true) => parts[0].push(t),
                    (true, false) => parts[1].push(neg(c, &t)),
                    (false, false) => {
                        parts[0].clear();
                        parts[1].clear();
                        break;
                    }
                }
            }
            let [a, b] = parts;
            if !a.is_empty() && !b.is_empty() {
                splits.push((add(c, a), add(c, b)));
            }
        }
        // x-part of one term against y-part of the rest, by a product.
        for i in 0..terms.len().min(6) {
            let rest = add(
                c,
                (0..terms.len())
                    .filter(|k| *k != i)
                    .map(|k| terms[k].clone())
                    .collect(),
            );
            if rest.is_zero() {
                continue;
            }
            let quotient = factor(c, &div(c, &terms[i], &neg(c, &rest)))?;
            let mut parts = [c.one(), c.one()];
            let mut whole = true;
            for f in c.make_mul_args(&quotient) {
                match (free_of(&f, &left), free_of(&f, &right)) {
                    (_, true) => parts[0] = m2(c, &parts[0], &f),
                    (true, false) => parts[1] = div(c, &parts[1], &f),
                    (false, false) => whole = false,
                }
            }
            if whole {
                let [a, b] = parts;
                splits.push((a, b));
            }
        }
    }
    let mut out = vec![];
    for (a, b) in splits {
        if !has(&a, p) || !has(&b, q) {
            continue;
        }

        let ps = branches(c, &sub(c, &a, k), p)?;
        let qs = branches(c, &sub(c, &b, k), q)?;
        for p in &ps {
            for q in &qs {
                let u = add(
                    c,
                    vec![
                        antiderivative(c, p, x, &[])?,
                        antiderivative(c, q, y, &[])?,
                        e.constants[1].clone(),
                    ],
                );
                out.push(Candidate::Explicit(u));
            }
        }

        if !out.is_empty() {
            break;
        }
    }
    Ok(out)
}

/// The factors that some of the terms share, as divisors to try.
fn divisors(c: &Context, terms: &[Expr]) -> Vec<Expr> {
    let mut out: Vec<Expr> = vec![];
    for t in terms.iter().take(6) {
        for f in c.make_mul_args(t) {
            let (base, _) = base_exp(c, &f);
            for d in [f.clone(), base] {
                if !is_number(&d) && !out.contains(&d) {
                    out.push(d);
                }
            }
        }
    }
    out.truncate(10);
    let pairs: Vec<Expr> = (0..out.len())
        .flat_map(|i| (i + 1..out.len()).map(move |j| (i, j)))
        .map(|(i, j)| m2(c, &out[i], &out[j]))
        .collect();
    out.extend(pairs);
    out
}

/// `f(u, p) = 0`: `u` is a function of `x + C1*y`.
pub(super) fn no_variables(c: &Context, e: &Equation) -> Result<Vec<Candidate>> {
    if !free_of(&e.form, &e.variables) || !has(&e.form, &e.value) {
        return Ok(vec![]);
    }
    let n = e.variables.len();
    let s = dummy(c, "s");
    let mut names = vec![(e.slopes[0].clone(), s.clone())];
    let mut parts = vec![e.variables[0].clone(), e.constants[n - 1].clone()];
    for i in 1..n {
        names.push((e.slopes[i].clone(), m2(c, &e.constants[i - 1], &s)));
        parts.push(m2(c, &e.constants[i - 1], &e.variables[i]));
    }
    let along = add(c, parts);
    let mut out = vec![];
    for g in branches(c, &c.subs_dict(&e.form, &names)?, &s)? {
        if g.is_zero() {
            continue;
        }
        let left = antiderivative(c, &ratio(c, &c.one(), &g)?, &e.value, &[])?;
        out.extend(relation(c, &left, &along, &e.value)?);
    }
    Ok(out)
}

/// `left(u) = right`, solved for `u` where that is possible.
pub(super) fn relation(c: &Context, left: &Expr, right: &Expr, u: &Expr) -> Result<Vec<Candidate>> {
    let name = dummy(c, "K");
    if !has_integral(left)
        && let Some(value) = isolate(c, left, &name, u)?
    {
        let value = subs(c, &value, &name, right)?;
        let mut out = vec![Candidate::Explicit(value.clone())];
        if is_even(c, left, u)? {
            out.insert(0, Candidate::Explicit(neg(c, &value)));
        }
        return Ok(out);
    }
    Ok(vec![Candidate::Implicit(left.clone(), right.clone())])
}

/// Equations that lose `u` for a power or the logarithm of it.
pub(super) fn in_a_power(c: &Context, e: &Equation) -> Result<Vec<Candidate>> {
    if !has(&e.form, &e.value) {
        return Ok(vec![]);
    }
    let one = c.one();
    // du = u**r dv
    for (p, q) in [(1, 1), (-1, 1), (-2, 1), (1, 2), (-1, 2), (2, 1), (3, 1)] {
        let r = rat(c, p, q);
        let scale = pow(c, &e.value, &r);
        let names: Vec<(Expr, Expr)> = e
            .slopes
            .iter()
            .map(|s| (s.clone(), m2(c, s, &scale)))
            .collect();
        let form = xreplace(&e.form, &names)?;
        let unit = subs(c, &form, &e.value, &one)?;
        if unit.is_zero() || has_infinity(&unit) {
            continue;
        }
        let quotient = simplify(c, &expand(c, &div(c, &expand(c, &form)?, &unit))?)?;
        if !free_of(&quotient, &e.variables) || !free_of(&quotient, &e.slopes) {
            continue;
        }
        let new = Equation {
            form: unit,
            ..e.clone()
        };
        let mut found = slopes_only(c, &new)?;
        if found.is_empty() {
            found = separated(c, &new)?;
        }
        if found.is_empty() {
            continue;
        }
        let mut out = vec![];
        for s in found {
            let Candidate::Explicit(v) = s else {
                continue;
            };
            if r.is_one() {
                out.push(Candidate::Explicit(exponential(c, &v)?));
                continue;
            }
            let k = sub(c, &one, &r);
            let value = pow(c, &m2(c, &k, &v), &powi(c, &k, -1));
            if is_even(c, &pow(c, &e.value, &k), &e.value)? {
                out.push(Candidate::Explicit(neg(c, &value)));
            }
            out.push(Candidate::Explicit(value));
        }
        return Ok(out);
    }
    Ok(vec![])
}
