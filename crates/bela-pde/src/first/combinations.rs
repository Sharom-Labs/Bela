//! First integrals of a system as sums of simple functions with constant
//! coefficients (Lagrange's multipliers): `x**2 + y**2 + u**2`, or
//! `log(x) + log(y) - 2*log(u)`, which is `x*y/u**2`.

use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;
use bela_polytools::prelude::*;

use crate::algebra::{rank, ratio, relations, terms, without_logarithms};

/// Independent integrals of `dv_i/ds = rates_i`.
pub fn combinations(c: &Context, variables: &[Expr], rates: &[Expr]) -> Result<Vec<Expr>> {
    const LARGE: i64 = 160;
    let whole = tuple(c, rates.to_vec());
    if c.count_ops(&whole) > LARGE || variables.len() > 5 {
        return Ok(vec![]);
    }
    // Common denominators and factors do not matter.
    let mut sum = vec![];
    for r in rates {
        sum.push(m2(c, r, &dummy(c, "k")));
    }
    let denominators = numer_denom(c, &together(c, &add(c, sum))?).1;
    let rates: Vec<Expr> = rates
        .iter()
        .map(|r| expand(c, &ratio(c, &m2(c, r, &denominators), &c.one())?))
        .collect::<Result<_>>()?;
    if rates.iter().any(|r| terms(c, r).len() > 24) {
        return Ok(vec![]);
    }
    let along = |rates: &[Expr], g: &Expr| -> Result<Expr> {
        let parts = variables
            .iter()
            .zip(rates)
            .map(|(v, r)| Ok(m2(c, &diff(c, g, v)?, r)))
            .collect::<Result<Vec<_>>>()?;
        expand(c, &add(c, parts))
    };
    let mut basis = vec![];
    let n = variables.len();
    // The kernel's free columns are the last ones: simple functions first.
    for (i, v) in variables.iter().enumerate() {
        basis.push((v.clone(), along(&rates, v)?));
        for w in &variables[i..] {
            let g = m2(c, v, w);
            basis.push((g.clone(), along(&rates, &g)?));
        }
    }
    // `P` with `dP/ds = K*P`: then `log(P)` grows by the polynomial `K`.
    let mut candidates: Vec<Expr> = variables.to_vec();
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (&variables[i], &variables[j]);
            candidates.push(a2(c, a, b));
            candidates.push(sub(c, a, b));
            let (a, b) = (powi(c, a, 2), powi(c, b, 2));
            candidates.push(a2(c, &a, &b));
            for k in j + 1..n {
                let w = &variables[k];
                candidates.push(add(
                    c,
                    vec![variables[i].clone(), variables[j].clone(), w.clone()],
                ));
                candidates.push(add(c, vec![a.clone(), b.clone(), powi(c, w, 2)]));
            }
        }
    }
    candidates.push(add(c, variables.to_vec()));
    candidates.extend(eigenvectors(c, variables, &rates)?);
    let mut seen: Vec<Expr> = vec![];
    for p in candidates {
        if p.is_zero() || seen.contains(&p) || seen.contains(&neg(c, &p)) {
            continue;
        }
        seen.push(p.clone());
        let g = along(&rates, &p)?;
        let k = ratio(c, &g, &p)?;
        if !has_denominator(c, &k, variables)? {
            basis.push((log(c, &p)?, expand(c, &k)?));
        }
    }
    let images: Vec<Expr> = basis.iter().map(|(_, g)| g.clone()).collect();
    let mut found = vec![];
    for k in relations(c, &images, variables)? {
        let e = add(
            c,
            basis
                .iter()
                .zip(&k)
                .map(|((g, _), k)| m2(c, k, g))
                .collect(),
        );
        let e = without_logarithms(c, &e, None)?;
        found.push(e);
    }
    found.sort_by_key(|e| c.count_ops(e));
    let mut out: Vec<Expr> = vec![];
    for e in found {
        out.push(e);
        if rank(c, &out, variables)? < out.len() {
            out.pop();
        }
        if out.len() + 1 == n {
            break;
        }
    }
    Ok(out)
}

fn has_denominator(c: &Context, e: &Expr, variables: &[Expr]) -> Result<bool> {
    let d = numer_denom(c, &together(c, e)?).1;
    Ok(variables.iter().any(|v| has(&d, v)))
}

/// Linear functions with `dP/ds = k*P` for constant `k`, when the rates are
/// linear.
fn eigenvectors(c: &Context, variables: &[Expr], rates: &[Expr]) -> Result<Vec<Expr>> {
    let n = variables.len();
    let mut matrix = vec![];
    for r in rates {
        let row: Vec<Expr> = variables
            .iter()
            .map(|v| diff(c, r, v))
            .collect::<Result<_>>()?;
        if row.iter().any(|k| variables.iter().any(|v| has(k, v))) {
            return Ok(vec![]);
        }
        matrix.push(row);
    }
    let zeros: Vec<(Expr, Expr)> = variables.iter().map(|v| (v.clone(), c.zero())).collect();
    let k = dummy(c, "k");
    let shifted: Vec<Vec<Expr>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| {
                    if i == j {
                        sub(c, &matrix[i][j], &k)
                    } else {
                        matrix[i][j].clone()
                    }
                })
                .collect()
        })
        .collect();
    let (_, factors) = c.factor_list(
        &expand(c, &determinant(c, &shifted))?,
        std::slice::from_ref(&k),
    )?;
    let mut out = vec![];
    for (f, _) in factors {
        let slope = diff(c, &f, &k)?;
        if slope.is_zero() || has(&slope, &k) {
            continue;
        }
        let value = ratio(c, &neg(c, &subs(c, &f, &k, &c.zero())?), &slope)?;
        if value.is_zero() {
            continue;
        }
        // sum(l_i*matrix[i]) = value*l
        let marks: Vec<Expr> = (0..n).map(|_| dummy(c, "e")).collect();
        let columns: Vec<Expr> = (0..n)
            .map(|i| {
                let row = (0..n)
                    .map(|j| Ok(m2(c, &subs(c, &shifted[i][j], &k, &value)?, &marks[j])))
                    .collect::<Result<Vec<_>>>()?;
                Ok(add(c, row))
            })
            .collect::<Result<_>>()?;
        for l in relations(c, &columns, &marks)? {
            let mut parts = vec![];
            for i in 0..n {
                let rest = c.subs_dict(&rates[i], &zeros)?;
                parts.push(m2(
                    c,
                    &l[i],
                    &a2(c, &variables[i], &ratio(c, &rest, &value)?),
                ));
            }
            out.push(add(c, parts));
        }
    }
    Ok(out)
}

fn determinant(c: &Context, m: &[Vec<Expr>]) -> Expr {
    let [first, rest @ ..] = m else {
        return c.one();
    };
    let parts = first
        .iter()
        .enumerate()
        .filter(|(_, k)| !k.is_zero())
        .map(|(j, k)| {
            let minor: Vec<Vec<Expr>> = rest
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.remove(j);
                    row
                })
                .collect();
            let d = m2(c, k, &determinant(c, &minor));
            if j % 2 == 0 { d } else { neg(c, &d) }
        })
        .collect();
    add(c, parts)
}
