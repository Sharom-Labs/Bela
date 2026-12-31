//! The affine fields that leave an equation as it is.
use num_complex::Complex64;

#[allow(unused_imports)]
use crate::prelude::*;

use super::Field;
use crate::Result;
use crate::expr::{Context, Expr};
use crate::number::Number;
use crate::ode::reduction::{Jet, attempt, scaling};
use crate::ode::riccati::linearization::{numeric, sample_values};
use crate::ode::util::*;

/// The work for the exact linear equations of the coefficients.
const EXACT: u64 = 400_000;
const PLACES: usize = 9;
/// The coefficient that has to be zero, `b` or `d`: such a field is preferred.
const WITHOUT: [Option<usize>; 3] = [Some(1), Some(3), None];

/// A field is a symmetry if the product of its coefficients with each row is
/// zero where the equation holds.
fn row(c: &Context, j: &Jet) -> Result<[Expr; 6]> {
    let [x, y, p] = [&j.x, &j.y, &j.p];
    let (by_x, by_y) = (diff(c, &j.e, x)?, diff(c, &j.e, y)?);
    let by_p = m2(c, p, &diff(c, &j.e, p)?);
    Ok([
        sub(c, &m2(c, x, &by_x), &by_p),
        sub(c, &m2(c, y, &by_x), &m2(c, p, &by_p)),
        by_x.clone(),
        a2(c, &m2(c, x, &by_y), &div(c, &by_p, p)),
        a2(c, &m2(c, y, &by_y), &by_p),
        by_y,
    ])
}

fn number(c: &Context, z: Complex64) -> Option<Expr> {
    let part = |v: f64| Number::float(v).map(|n| c.number(n));
    if z.im == 0.0 {
        return part(z.re);
    }
    Some(a2(
        c,
        &part(z.re)?,
        &m2(c, &part(z.im)?, &c.imaginary_unit()),
    ))
}

/// The rows at some points where the equation holds, with numbers for the
/// parameters.
struct Sample {
    known: Vec<(Expr, Expr)>,
    rows: Vec<[Complex64; 6]>,
}

/// The sample, with one of two choices for the parameters.
fn rows(c: &Context, j: &Jet, row: &[Expr; 6], second: bool) -> Result<Option<Sample>> {
    let mut parameters = vec![(j.x.clone(), c.one())];
    for s in [&j.y, &j.p] {
        parameters.push((s.clone(), c.one()));
    }
    sample_values(c, &j.x, [&j.e], &mut parameters);
    let mut known = parameters.split_off(3);
    if second {
        for (i, (_, value)) in known.iter_mut().enumerate() {
            *value = m2(c, value, &int(c, 2 + i as i64));
        }
    }
    let known = &known[..];
    let e = xreplace(&j.e, known)?;
    let slope = diff(c, &e, &j.p)?;
    let mut here = row.clone();
    for r in &mut here {
        *r = xreplace(r, known)?;
    }
    let mut out = vec![];
    for n in 0..3 * PLACES as i64 {
        let mut at = vec![
            (j.x.clone(), rat(c, 7 + 5 * n, 13)),
            (j.y.clone(), rat(c, 23 + 7 * n, 19 + n)),
        ];
        let e = xreplace(&e, &at)?;
        let slope = xreplace(&slope, &at)?;
        let mut p = Complex64::new(0.7 + 0.1 * n as f64, 0.4);
        let mut settled = false;
        for _ in 0..40 {
            let Some(value) = number(c, p) else { break };
            let there = [(j.p.clone(), value)];
            let (Some(a), Some(b)) = (numeric(c, &e, &there), numeric(c, &slope, &there)) else {
                break;
            };
            let step = a / b;
            if !step.is_finite() {
                break;
            }
            p -= step;
            if step.norm() <= 1e-13 * (1.0 + p.norm()) {
                settled = true;
                break;
            }
        }
        let Some(p) = number(c, p).filter(|_| settled) else {
            if n > 6 && out.is_empty() {
                return Ok(None);
            }
            continue;
        };
        at.push((j.p.clone(), p));
        let values: Option<Vec<Complex64>> = here.iter().map(|e| numeric(c, e, &at)).collect();
        if let Some(values) = values {
            let size = values.iter().map(|z| z.norm()).fold(0.0, f64::max);
            if size > 0.0 {
                out.push(std::array::from_fn(|i| values[i] / size));
            }
        }
        if out.len() == PLACES {
            break;
        }
        bela_core::interrupt::check_work()?;
    }
    let known = known.to_vec();
    Ok((out.len() == PLACES).then_some(Sample { known, rows: out }))
}

/// A basis of the fields that are orthogonal to all rows, by elimination.
fn kernel(rows: &[[Complex64; 6]]) -> Vec<[Complex64; 6]> {
    let mut m = rows.to_vec();
    let mut pivots = vec![];
    for column in 0..6 {
        let done = pivots.len();
        let best =
            (done..m.len()).max_by(|&a, &b| m[a][column].norm().total_cmp(&m[b][column].norm()));
        let Some(best) = best.filter(|&i| m[i][column].norm() > 1e-7) else {
            continue;
        };
        m.swap(done, best);
        let pivot = m[done];
        let scaled: [Complex64; 6] = std::array::from_fn(|i| pivot[i] / pivot[column]);
        m[done] = scaled;
        for (i, r) in m.iter_mut().enumerate() {
            if i != done {
                let factor = r[column];
                *r = std::array::from_fn(|k| r[k] - factor * scaled[k]);
            }
        }
        pivots.push(column);
    }
    (0..6)
        .filter(|k| !pivots.contains(k))
        .map(|k| {
            let mut v = [Complex64::ZERO; 6];
            v[k] = Complex64::ONE;
            for (i, &column) in pivots.iter().enumerate() {
                v[column] = -m[i][k];
            }
            v
        })
        .collect()
}

fn is_symmetry(c: &Context, sample: &Sample, field: &Field) -> bool {
    let value = |e| numeric(c, e, &sample.known);
    let values: Option<Vec<Complex64>> = field.iter().map(value).collect();
    let Some(values) = values else { return false };
    let size: f64 = values.iter().map(|z| z.norm()).sum();
    sample.rows.iter().all(|r| {
        let sum: Complex64 = r.iter().zip(&values).map(|(a, b)| a * b).sum();
        sum.norm() <= 1e-7 * size
    })
}

/// The fraction with a small denominator near `z`.
pub(super) fn fraction(c: &Context, z: Complex64) -> Option<Expr> {
    if z.im.abs() > 1e-7 {
        return None;
    }
    (1..=24i64).find_map(|q| {
        let p = (z.re * q as f64).round();
        ((z.re * q as f64 - p).abs() < 1e-6 && p.abs() < 1e4).then(|| rat(c, p as i64, q))
    })
}

/// The coefficients of the different products of factors with one of the symbols
/// `of` in `e`, which is zero if all of them are.
pub(super) fn independent(c: &Context, e: &Expr, of: &[&Expr]) -> Result<Vec<Expr>> {
    let whole = powsimp(c, &expand(c, e)?);
    let mut parts: Vec<(Expr, Vec<Expr>)> = vec![];
    for term in c.make_add_args(&whole) {
        let (with, without): (Vec<_>, Vec<_>) = c
            .make_mul_args(&term)
            .into_iter()
            .partition(|f| of.iter().any(|s| has(f, s)));
        let (with, without) = (mul(c, with), mul(c, without));
        match parts.iter_mut().find(|(w, _)| *w == with) {
            Some(part) => part.1.push(without),
            None => parts.push((with, vec![without])),
        }
    }
    Ok(parts.into_iter().map(|(_, sum)| add(c, sum)).collect())
}

/// The coefficients from the parts of the equation with the variables, which
/// are taken as independent. This finds those with parameters in them.
fn exact(c: &Context, j: &Jet, row: &[Expr; 6]) -> Result<Vec<Field>> {
    let unknown: Vec<Expr> = (0..6).map(|_| dummy(c, "c")).collect();
    let more: Vec<Expr> = (0..2).map(|_| dummy(c, "m")).collect();
    let mut terms: Vec<Expr> = unknown.iter().zip(row).map(|(u, r)| m2(c, u, r)).collect();
    let factor = a2(c, &more[0], &m2(c, &more[1], &j.p));
    terms.push(m2(c, &factor, &j.e));
    let equations = independent(c, &add(c, terms), &[&j.x, &j.y, &j.p])?;
    let symbols: Vec<Expr> = unknown.iter().chain(&more).cloned().collect();
    let mut out = vec![];
    for without in WITHOUT {
        let mut equations = equations.clone();
        equations.extend(without.map(|i| unknown[i].clone()));
        if let Some(values) = c.linsolve_eqs(&equations, &symbols)? {
            out.extend(basis(c, &symbols, &values)?);
        }
        if !out.is_empty() {
            break;
        }
    }
    Ok(out)
}

fn basis(c: &Context, symbols: &[Expr], values: &[Expr]) -> Result<Vec<Field>> {
    let mut out = vec![];
    for s in symbols {
        if !values.iter().any(|v| has(v, s)) {
            continue;
        }
        let pairs: Vec<(Expr, Expr)> = symbols
            .iter()
            .map(|t| (t.clone(), if t == s { c.one() } else { c.zero() }))
            .collect();
        let mut field = vec![];
        for v in &values[..6] {
            field.push(cancel(c, &subs_dict(c, v, &pairs)?)?);
        }
        if field.iter().any(|e| !e.is_zero()) {
            out.extend(field.try_into().ok());
        }
    }
    Ok(out)
}

/// The fields that can be used, those with the shortest invariants first.
pub(super) fn fields(c: &Context, j: &Jet) -> Result<Vec<Field>> {
    let row = row(c, j)?;
    let Some(sample) = rows(c, j, &row, false)? else {
        return Ok(vec![]);
    };
    if [0, 6].contains(&kernel(&sample.rows).len()) {
        return Ok(vec![]);
    }
    let mut out: Vec<Field> = vec![];
    for without in WITHOUT {
        let mut rows = sample.rows.clone();
        rows.extend(without.map(|i| {
            let mut unit = [Complex64::ZERO; 6];
            unit[i] = Complex64::ONE;
            unit
        }));
        for v in kernel(&rows) {
            let values: Option<Vec<Expr>> = v.iter().map(|&z| fraction(c, z)).collect();
            out.extend(values.and_then(|v| v.try_into().ok()));
        }
    }
    let zero = || c.zero();
    if let Some(found) = attempt(EXACT, || scaling::scalings(c, j))? {
        for s in found {
            if let scaling::Scaling::Both(n) = s {
                out.push([c.one(), zero(), zero(), zero(), n, zero()]);
            }
        }
    }
    // A function of m*x + n*y, and of y'.
    if let Some(ratio) = attempt(EXACT, || cancel(c, &div(c, &row[2], &row[5])))?
        && ![&j.x, &j.y, &j.p].iter().any(|s| has(&ratio, s))
        && !has_infinity(&ratio)
    {
        out.push([zero(), zero(), c.one(), zero(), zero(), neg(c, &ratio)]);
    }
    if !sample.known.is_empty() {
        out.extend(attempt(EXACT, || exact(c, j, &row))?.unwrap_or_default());
        // A number that belongs to the values of the parameters is none.
        let Some(other) = rows(c, j, &row, true)? else {
            return Ok(vec![]);
        };
        out.retain(|f| is_symmetry(c, &other, f));
    }
    out.retain(|f| is_symmetry(c, &sample, f));
    // Those of a linear equation, y -> y + k*g(x), don't help.
    out.retain(|f| !(f[0].is_zero() && f[1].is_zero() && f[2].is_zero()));
    out.sort_by_key(|f| {
        let both = !f[1].is_zero() && !f[3].is_zero();
        let size: i64 = f
            .iter()
            .map(|e| 1 + c.count_ops(e) - i64::from(e.is_zero()))
            .sum();
        (both, !f[1].is_zero() || !f[3].is_zero(), size)
    });
    let mut distinct: Vec<Field> = vec![];
    for f in out {
        if !distinct.contains(&f) {
            distinct.push(f);
        }
    }
    distinct.truncate(4);
    Ok(distinct)
}

/// `[g, h]`, products of a power and an exponential, if `h(y)*y'/g(x)` is
/// constant where the equation holds: every solution is a straight line for the
/// integrals of `g(x)` and `h(y)` as coordinates.
pub(super) fn lines(c: &Context, j: &Jet) -> Result<Option<[Expr; 2]>> {
    let (x, y, p) = (&j.x, &j.y, &j.p);
    let by_y = diff(c, &j.e, y)?;
    if by_y.is_zero() {
        return Ok(None);
    }
    let along = a2(c, &diff(c, &j.e, x)?, &m2(c, p, &by_y));
    let by_p = m2(c, p, &diff(c, &j.e, p)?);
    let square = m2(c, p, &by_p);
    let row = [
        neg(c, &div(c, &by_p, x)),
        neg(c, &by_p),
        div(c, &square, y),
        square,
        along,
        c.zero(),
    ];
    let mut both = vec![];
    for second in [false, true] {
        let Some(sample) = rows(c, j, &row, second)? else {
            return Ok(None);
        };
        both.extend(sample.rows.iter().map(|r| r[..5].to_vec()));
    }
    let Some(found) = super::factor::exponents(both, 4) else {
        return Ok(None);
    };
    let found: Option<Vec<Expr>> = found.iter().map(|&z| fraction(c, z)).collect();
    let Some([m, a, n, b]) = found.as_deref() else {
        return Ok(None);
    };
    let of = |s: &Expr, power: &Expr, rate: &Expr| -> Result<Expr> {
        Ok(m2(c, &pow(c, s, power), &exp(c, &m2(c, rate, s))?))
    };
    Ok(Some([of(x, m, a)?, of(y, n, b)?]))
}
