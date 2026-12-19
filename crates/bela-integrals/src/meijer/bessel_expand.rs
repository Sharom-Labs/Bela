//! Lommel reduction of integer-order Bessel-product G primitives.
//!
//! The inverse-Mellin product formula is the one in `lookup`. Its integer
//! contiguous family is reduced in the differential basis (J0²,J0 J1,J1²).
//! This is G-primitive simplification, after antiderivative augmentation, not
//! a separate public integration method. Coefficients are solved exactly.
//! References: Luke vol. 1 §5.3; SymPy 1.14 hyperexpand's Bessel bases.
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::rewrite::{integer, monomial, normalize, project};
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeMap;
type Laurent = BTreeMap<i64, Expr>;

fn add(c: &Context, p: &mut Laurent, k: i64, v: Expr) {
    let old = p.remove(&k).unwrap_or_else(|| c.zero());
    let v = c.add_(vec![old, v]);
    if !v.is_zero() {
        p.insert(k, v);
    }
}
fn product(c: &Context, a: &Laurent, b: &Laurent) -> Laurent {
    let mut out = Laurent::new();
    for (i, x) in a {
        for (j, y) in b {
            add(c, &mut out, i + j, c.mul_(vec![x.clone(), y.clone()]));
        }
    }
    out
}
/// J_n = u_n(t) J_0 + v_n(t) J_1, by the exact order recurrence.
fn order(c: &Context, n: i64) -> [Laurent; 2] {
    let mut j0 = [Laurent::from([(0, c.one())]), Laurent::new()];
    let mut j1 = [Laurent::new(), Laurent::from([(0, c.one())])];
    if n == 0 {
        return j0;
    }
    for k in 1..n {
        let mut next = [Laurent::new(), Laurent::new()];
        for i in 0..2 {
            for (p, v) in &j1[i] {
                add(
                    c,
                    &mut next[i],
                    p - 1,
                    c.mul_(vec![c.int(2 * k), v.clone()]),
                );
            }
            for (p, v) in &j0[i] {
                add(c, &mut next[i], *p, c.neg_(v));
            }
        }
        j0 = j1;
        j1 = next;
    }
    j1
}
/// Rational row reduction. All entries here are literal exact rationals;
/// there is no floating pattern fitting, assumption division or numeric oracle.
fn solve(c: &Context, mut a: Vec<Vec<Expr>>, cols: usize) -> Option<Vec<Expr>> {
    let mut pivots = vec![];
    let mut row = 0;
    for col in 0..cols {
        let Some(p) = (row..a.len()).find(|i| !a[*i][col].is_zero()) else {
            continue;
        };
        a.swap(row, p);
        let pivot = a[row][col].clone();
        for entry in &mut a[row][col..=cols] {
            *entry = c.div_(entry, &pivot);
        }
        let pivotrow = a[row][col..=cols].to_vec();
        for (i, entries) in a.iter_mut().enumerate() {
            if i == row || entries[col].is_zero() {
                continue;
            }
            let factor = entries[col].clone();
            for (entry, pivot) in entries[col..=cols].iter_mut().zip(&pivotrow) {
                *entry = c.sub_(entry, &c.mul_(vec![factor.clone(), pivot.clone()]));
            }
        }
        pivots.push(col);
        row += 1;
        if row == a.len() {
            break;
        }
    }
    if a.iter()
        .any(|v| v[..cols].iter().all(Expr::is_zero) && !v[cols].is_zero())
    {
        return None;
    }
    let mut out = vec![c.zero(); cols];
    for (r, col) in pivots.into_iter().enumerate() {
        out[col] = a[r][cols].clone();
    }
    Some(out)
}
fn lommel(c: &Context, orders: (i64, i64), power: i64, t: &Expr) -> Option<Expr> {
    let a = order(c, orders.0);
    let b = order(c, orders.1);
    let mut rhs = [
        product(c, &a[0], &b[0]),
        product(c, &a[0], &b[1]),
        product(c, &a[1], &b[1]),
    ];
    for (k, v) in product(c, &a[1], &b[0]) {
        add(c, &mut rhs[1], k, v);
    }
    let min = rhs.iter().flat_map(|p| p.keys()).min().copied()? + power;
    let max = rhs.iter().flat_map(|p| p.keys()).max().copied()? + power;
    // The order recurrence bounds the Laurent pole order; non-Lommel
    // families are left in G/hyper form rather than inventing a primitive.
    for radius in 0..=orders.0.max(orders.1) + power.abs() + 2 {
        let lo = min + 1 - 2 * radius;
        let hi = max + 1 + 2 * radius;
        let width = usize::try_from(hi - lo + 1).ok()?;
        let rows = 3 * (width + 1);
        let cols = 3 * width;
        let mut matrix = vec![vec![c.zero(); cols + 1]; rows];
        let row = |basis: usize, k: i64| basis * (width + 1) + (k - (lo - 1)) as usize;
        for basis in 0..3 {
            for (k, v) in &rhs[basis] {
                matrix[row(basis, k + power)][cols] = v.clone();
            }
        }
        for basis in 0..3 {
            for k in lo..=hi {
                let col = basis * width + (k - lo) as usize;
                // d(J0²)=-2 J0 J1; d(J0 J1)=J0²-J0 J1/t-J1²;
                // d(J1²)=2 J0 J1-2 J1²/t.
                let diagonal = k - if basis == 0 {
                    0
                } else if basis == 1 {
                    1
                } else {
                    2
                };
                matrix[row(basis, k - 1)][col] = c.int(diagonal);
                match basis {
                    0 => matrix[row(1, k)][col] = c.int(-2),
                    1 => {
                        matrix[row(0, k)][col] = c.one();
                        matrix[row(2, k)][col] = c.int(-1);
                    }
                    _ => matrix[row(1, k)][col] = c.int(2),
                }
            }
        }
        let Some(solution) = solve(c, matrix, cols) else {
            continue;
        };
        let j0 = c.func_(Func::Besselj, vec![c.zero(), t.clone()]);
        let j1 = c.func_(Func::Besselj, vec![c.one(), t.clone()]);
        let basis = [
            c.pow_(&j0, &c.int(2)),
            c.mul_(vec![j0, j1.clone()]),
            c.pow_(&j1, &c.int(2)),
        ];
        let mut out = vec![];
        for i in 0..3 {
            for k in lo..=hi {
                let v = &solution[i * width + (k - lo) as usize];
                if !v.is_zero() {
                    out.push(c.mul_(vec![v.clone(), c.pow_(t, &c.int(k)), basis[i].clone()]));
                }
            }
        }
        return Some(c.add_(out));
    }
    None
}

/// Recognize the *G parameter family*, not an input expression. It also
/// applies to directly supplied G functions with the same Mellin data.
pub(super) fn primitive(
    c: &Context,
    g: &G,
    x: &Expr,
    exponent: &Expr,
    fac: &Expr,
    coefficient: &Expr,
) -> Result<Option<Expr>> {
    if g.an.len() != 1 || g.ap.len() != 3 || g.bm != [c.mj_rat(1, 2), c.one()] || !g.bq.is_empty() {
        return Ok(None);
    }
    let sum = c.sub_(&c.one(), &g.an[0]);
    let mut expected = vec![c.one(), c.one(), c.add_(vec![sum.clone(), c.one()])];
    crate::order::ordered(&mut expected);
    let mut actual = g.ap.clone();
    crate::order::ordered(&mut actual);
    let orders = if expected == actual {
        let Some(n) = integer(&sum).filter(|n| *n >= 0) else {
            return Ok(None);
        };
        (n, n)
    } else {
        let n = c.sub_(&sum, &c.mj_rat(1, 2));
        let mut expected = vec![c.mj_rat(1, 2), c.mj_rat(3, 2), c.add_(vec![sum, c.one()])];
        crate::order::ordered(&mut expected);
        if expected != actual {
            return Ok(None);
        }
        let Some(n) = integer(&n).filter(|n| *n >= 0) else {
            return Ok(None);
        };
        (n, n + 1)
    };
    let Some((scale, b)) = monomial(c, &g.argument, x) else {
        return Ok(None);
    };
    let q = c.div_(&c.neg_(&b), &c.int(2));
    let rho = c.div_(exponent, &q);
    let Some(power) = integer(&c.sub_(&rho, &c.one())) else {
        return Ok(None);
    };
    let p = normalize(c, &c.pow_(&scale, &c.mj_rat(-1, 2)))?;
    let t = project(c, &normalize(c, &c.mul_(vec![p.clone(), c.pow_(x, &q)]))?)?;
    let Some(closed) = lommel(c, orders, power, &t) else {
        return Ok(None);
    };
    let prefactor = c.div_(
        &c.mul_(vec![
            fac.clone(),
            coefficient.clone(),
            c.pow_(&c.special(Special::Pi), &c.mj_rat(1, 2)),
        ]),
        &c.mul_(vec![q, c.pow_(&p, &rho)]),
    );
    Ok(Some(normalize(c, &c.mul_(vec![prefactor, closed]))?))
}
