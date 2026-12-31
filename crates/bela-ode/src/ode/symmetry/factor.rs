//! Integrating factors `f1**a1*f2**a2*...` of `m*dx + n*dy = 0` from curves
//! `f = 0` that the equation suggests (G. Darboux, 1878), and from
//! exponentials of simple functions.
use num_complex::Complex64;

#[allow(unused_imports)]
use crate::prelude::*;

use super::Linear;
use super::find::{fraction, independent};
use crate::Result;
use crate::expr::{Context, Expr, Node};
use crate::ode::reduction::{INVERSION, attempt, primitive, tidy};
use crate::ode::riccati::linearization::{numeric, sample_values};
use crate::ode::util::*;
use crate::solve::SolveFlags;

/// The work for the exact linear equations of the exponents.
const EXACT: u64 = 300_000;
const MANY: usize = 14;

/// `f`, or `exp(f)`.
struct Curve {
    f: Expr,
    exponential: bool,
}

fn curves(c: &Context, l: &Linear) -> Result<Vec<Curve>> {
    let (x, y) = (&l.x, &l.y);
    let radial = a2(c, &m2(c, x, &l.m), &m2(c, y, &l.n));
    let mut out: Vec<Expr> = vec![x.clone(), y.clone()];
    for e in [&l.n, &l.m, &radial] {
        let product = attempt(EXACT, || factor(c, &numer_denom(c, &together(c, e)?).0))?;
        for f in c.make_mul_args(&product.unwrap_or_else(|| e.clone())) {
            let base = match f.node() {
                Node::Pow([base, p]) if !has(p, x) && !has(p, y) => base.clone(),
                _ => f,
            };
            if (has(&base, x) || has(&base, y)) && !out.contains(&base) && c.count_ops(&base) < 40 {
                out.push(base);
            }
        }
    }
    let square = a2(c, &powi(c, x, 2), &powi(c, y, 2));
    for f in [a2(c, x, y), sub(c, x, y), square] {
        if !out.contains(&f) && !out.contains(&neg(c, &f)) {
            out.push(f);
        }
    }
    let plain = |f| Curve {
        f,
        exponential: false,
    };
    let mut out: Vec<Curve> = out.into_iter().take(MANY - 3).map(plain).collect();
    for f in [x.clone(), y.clone(), m2(c, x, y)] {
        out.push(Curve {
            f,
            exponential: true,
        });
    }
    Ok(out)
}

/// One set of exponents with which each row, times them and -1, is zero.
pub(super) fn exponents(mut m: Vec<Vec<Complex64>>, count: usize) -> Option<Vec<Complex64>> {
    let mut pivots = vec![];
    for column in 0..=count {
        let done = pivots.len();
        let size = |r: &Vec<Complex64>| r[column].norm();
        let best = (done..m.len()).max_by(|&a, &b| size(&m[a]).total_cmp(&size(&m[b])));
        let Some(best) = best.filter(|&i| size(&m[i]) > 1e-7) else {
            continue;
        };
        if column == count {
            return None;
        }
        m.swap(done, best);
        let pivot = m[done][column];
        m[done].iter_mut().for_each(|z| *z /= pivot);
        let row = m[done].clone();
        for (i, r) in m.iter_mut().enumerate() {
            if i != done {
                let by = r[column];
                r.iter_mut().zip(&row).for_each(|(z, p)| *z -= by * p);
            }
        }
        pivots.push(column);
    }
    let mut out = vec![Complex64::ZERO; count];
    for (i, &column) in pivots.iter().enumerate() {
        out[column] = m[i][count];
    }
    Some(out)
}

/// The integrating factor, and the curves on which it isn't finite.
fn integrating(c: &Context, l: &Linear) -> Result<Option<(Expr, Vec<Expr>)>> {
    let (x, y) = (&l.x, &l.y);
    let curves = curves(c, l)?;
    let mut terms = vec![];
    for curve in &curves {
        let by_x = m2(c, &l.n, &diff(c, &curve.f, x)?);
        let along = sub(c, &m2(c, &l.m, &diff(c, &curve.f, y)?), &by_x);
        terms.push(if curve.exponential {
            along
        } else {
            div(c, &along, &curve.f)
        });
    }
    let gap = sub(c, &diff(c, &l.n, x)?, &diff(c, &l.m, y)?);
    terms.push(gap);
    let mut at = vec![(x.clone(), c.one()), (y.clone(), c.one())];
    sample_values(c, x, &terms, &mut at);
    let known = at.split_off(2);
    let mut rows = vec![];
    for n in 0..3 * terms.len() as i64 {
        let mut there = known.clone();
        if n % 2 == 1 {
            for (i, (_, value)) in there.iter_mut().enumerate() {
                *value = m2(c, value, &int(c, 2 + i as i64));
            }
        }
        there.push((x.clone(), rat(c, 6 + 5 * n, 11 + n)));
        there.push((y.clone(), rat(c, 29 - 3 * n, 17 + n)));
        let row: Option<Vec<_>> = terms.iter().map(|t| numeric(c, t, &there)).collect();
        if let Some(mut row) = row {
            let size = row.iter().map(|z| z.norm()).fold(0.0, f64::max);
            if size > 0.0 {
                row.iter_mut().for_each(|z| *z /= size);
                rows.push(row);
            }
        } else if n > 6 && rows.is_empty() {
            return Ok(None);
        }
    }
    if rows.len() < 2 * terms.len() {
        return Ok(None);
    }
    let found = exponents(rows, curves.len()).and_then(|found| {
        found
            .iter()
            .map(|&z| fraction(c, z))
            .collect::<Option<Vec<_>>>()
    });
    let found = match found {
        Some(found) => found,
        None if known.is_empty() => return Ok(None),
        None => match attempt(EXACT, || with_parameters(c, l, &curves, &terms))? {
            Some(Some(found)) => found,
            _ => return Ok(None),
        },
    };
    let mut factors = vec![];
    let mut poles = vec![];
    for (curve, power) in curves.iter().zip(&found) {
        if curve.exponential {
            factors.push(exp(c, &m2(c, power, &curve.f))?);
            continue;
        }
        factors.push(pow(c, &curve.f, power));
        if !power.is_zero() && crate::assume::facts(power).positive() != Some(true) {
            poles.push(curve.f.clone());
        }
    }
    Ok(Some((mul(c, factors), poles)))
}

fn with_parameters(
    c: &Context,
    l: &Linear,
    curves: &[Curve],
    terms: &[Expr],
) -> Result<Option<Vec<Expr>>> {
    let unknown: Vec<Expr> = curves.iter().map(|_| dummy(c, "a")).collect();
    let mut sum: Vec<Expr> = unknown
        .iter()
        .zip(terms)
        .map(|(u, t)| m2(c, u, t))
        .collect();
    sum.push(neg(c, &terms[curves.len()]));
    let whole = numer_denom(c, &together(c, &add(c, sum))?).0;
    let equations = independent(c, &whole, &[&l.x, &l.y])?;
    let Some(values) = c.linsolve_eqs(&equations, &unknown)? else {
        return Ok(None);
    };
    let pairs: Vec<_> = unknown.iter().map(|u| (u.clone(), c.zero())).collect();
    let mut out = vec![];
    for v in values {
        out.push(cancel(c, &subs_dict(c, &v, &pairs)?)?);
    }
    Ok(Some(out))
}

/// `u(x, y)` with `du = m*dx + n*dy`.
fn potential(c: &Context, m: &Expr, n: &Expr, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
    let first = primitive(c, m, x)?;
    if has_integral(&first) {
        return Ok(None);
    }
    let mut rest = tidy(c, &sub(c, n, &diff(c, &first, y)?));
    if has(&rest, x) {
        let short = attempt(INVERSION, || simplify(c, &rest))?;
        rest = short.unwrap_or(rest);
        if has(&rest, x) {
            return Ok(None);
        }
    }
    let second = primitive(c, &rest, y)?;
    Ok((!has_integral(&second)).then(|| a2(c, &first, &second)))
}

pub(super) fn relations(c: &Context, l: &Linear, k: &Expr) -> Result<Vec<Expr>> {
    let Some((factor, poles)) = integrating(c, l)? else {
        return Ok(vec![]);
    };
    let m = tidy(c, &m2(c, &factor, &l.m));
    let n = tidy(c, &m2(c, &factor, &l.n));
    let mut found = potential(c, &m, &n, &l.x, &l.y)?;
    if found.is_none() {
        found = potential(c, &n, &m, &l.y, &l.x)?;
    }
    let Some(found) = found.filter(|u| has(u, &l.y)) else {
        return Ok(vec![]);
    };
    let mut out = vec![eq(c, &found, k)?];
    // The curves where the factor isn't finite can be solutions of their own.
    for f in poles.iter().filter(|f| has(f, &l.y)) {
        let flags = SolveFlags {
            check: false,
            ..SolveFlags::default()
        };
        for value in attempt(INVERSION, || solve_list(c, f, &l.y, flags))?.unwrap_or_default() {
            if !has(&value, &l.y) {
                out.push(eq(c, &l.y, &value)?);
            }
        }
    }
    Ok(out)
}
