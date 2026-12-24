//! Sparse exact-field elimination for linear equation solving.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeMap;

use bela_polys::domain::{Coef, Dom};

use crate::Result;
use bela_polytools::poly::poly_err;

/// Exact-field Gauss-Jordan elimination without materializing or operating
/// on structural zeros. BTreeMap keeps column traversal deterministic.
pub(super) fn rref_sparse(
    rows: &mut [BTreeMap<usize, Coef>],
    ncols: usize,
    dom: &Dom,
) -> Result<Vec<usize>> {
    if matches!(dom, Dom::QQ) && rows.len() >= ncols && full_column_rank_mod_p(rows, ncols) {
        // Rank over GF(p) never exceeds the rank over QQ, so every column
        // is a pivot and the form is the identity over zero rows. (An
        // inconsistent system lands here; its exact elimination can grow
        // entries to thousands of bits.)
        for (i, row) in rows.iter_mut().enumerate() {
            row.clear();
            if i < ncols {
                row.insert(i, dom.one());
            }
        }
        return Ok((0..ncols).collect());
    }
    if canonical(dom) {
        return sdm_irref(rows, ncols, dom);
    }
    let mut pivots = vec![];
    let mut r = 0;
    for col in 0..ncols {
        let Some(p) = (r..rows.len()).find(|&i| rows[i].contains_key(&col)) else {
            continue;
        };
        rows.swap(r, p);
        let inv = dom.exquo(&dom.one(), &rows[r][&col]).map_err(poly_err)?;
        for value in rows[r].values_mut() {
            *value = dom.mul(value, &inv);
        }
        let pivot = rows[r].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            if i == r {
                continue;
            }
            let Some(factor) = row.get(&col).cloned() else {
                continue;
            };
            for (&j, value) in &pivot {
                let product = dom.mul(&factor, value);
                let updated = match row.get(&j) {
                    Some(old) => dom.sub(old, &product),
                    None => dom.neg(&product),
                };
                if updated.is_zero() {
                    row.remove(&j);
                } else {
                    row.insert(j, updated);
                }
            }
        }
        pivots.push(col);
        r += 1;
        if r == rows.len() {
            break;
        }
    }
    Ok(pivots)
}

/// Gauss-Jordan elimination where an element other than zero may be zero as an
/// expression: `vanishes` is asked before anything is divided by a pivot. Of
/// the rows with a pivot in a column, the first is taken for which it says no;
/// it is an error if only undecided ones are left.
pub(super) fn rref_checked(
    rows: &mut [BTreeMap<usize, Coef>],
    ncols: usize,
    dom: &Dom,
    vanishes: &dyn Fn(&Coef) -> Result<bool>,
) -> Result<Vec<usize>> {
    let mut pivots = vec![];
    let mut r = 0;
    for col in 0..ncols {
        let mut found = None;
        let mut undecided = None;
        // Short rows with a number for the pivot first: they fill in least.
        let mut order: Vec<usize> = (r..rows.len()).collect();
        order.sort_by_cached_key(|&i| {
            let plain = rows[i].get(&col).is_some_and(|value| dom.is_one(value));
            (!plain, rows[i].len())
        });
        for i in order {
            let row = &mut rows[i];
            let Some(value) = row.get(&col) else {
                continue;
            };
            match vanishes(value) {
                Ok(true) => {
                    row.remove(&col);
                }
                Ok(false) => {
                    found = Some(i);
                    break;
                }
                Err(e) => undecided = Some(e),
            }
        }
        let Some(p) = found else {
            match undecided {
                Some(e) => return Err(e),
                None => continue,
            }
        };
        rows.swap(r, p);
        let inv = dom.exquo(&dom.one(), &rows[r][&col]).map_err(poly_err)?;
        for value in rows[r].values_mut() {
            *value = dom.mul(value, &inv);
        }
        let pivot = rows[r].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            let Some(factor) = row.get(&col).filter(|_| i != r).cloned() else {
                continue;
            };
            for (&j, value) in &pivot {
                let product = dom.mul(&factor, value);
                let updated = match row.get(&j) {
                    Some(old) => dom.sub(old, &product),
                    None => dom.neg(&product),
                };
                if j == col || updated.is_zero() {
                    row.remove(&j);
                } else {
                    row.insert(j, updated);
                }
            }
        }
        pivots.push(col);
        r += 1;
        if r == rows.len() {
            break;
        }
    }
    Ok(pivots)
}

/// Domains whose elements have one normal form, so the reduced row echelon
/// form does not depend on the order of the eliminations.
fn canonical(dom: &Dom) -> bool {
    matches!(
        dom,
        Dom::ZZ
            | Dom::QQ
            | Dom::Poly(_)
            | Dom::Frac(_)
            | Dom::ZZ_I
            | Dom::QQ_I
            | Dom::FF(_)
            | Dom::Alg(_)
    )
}

/// `sdm_irref`: SymPy's sparse Gauss-Jordan elimination. Rows are taken
/// last-first by their first column; each new row is reduced by the pivot
/// rows seen so far, and its pivot is then cancelled only from the earlier
/// rows that have a nonzero in that column (tracked per column), with rows
/// already reduced to their pivot set aside. Eliminating every pivot from
/// every earlier row instead, column by column, does far more arithmetic
/// on far larger entries: for a symbolic tridiagonal system, `O(n**2)`
/// operations on rational functions of degree `n` rather than `O(n)`.
///
/// The rows end up as the pivot rows in pivot order, then empty rows.
pub(super) fn sdm_irref(
    rows: &mut [BTreeMap<usize, Coef>],
    ncols: usize,
    dom: &Dom,
) -> Result<Vec<usize>> {
    use std::collections::BTreeSet;
    let mut arows: Vec<BTreeMap<usize, Coef>> = rows
        .iter_mut()
        .map(std::mem::take)
        .filter(|row| !row.is_empty())
        .collect();
    // Stable, as Python's `sorted(key=min)`.
    arows.sort_by_key(|row| row.keys().next().copied());
    let mut pivot_rows: Vec<Option<BTreeMap<usize, Coef>>> = vec![None; ncols];
    let mut reduced = vec![false; ncols];
    let mut nonreduced = vec![false; ncols];
    let mut nonzero_columns: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); ncols];
    // `row[l] -= f*pivot[l]` for the columns `l != skip` of `pivot`; `seen`
    // hears of each column that becomes nonzero (`true`) or zero (`false`).
    let axpy = |row: &mut BTreeMap<usize, Coef>,
                f: &Coef,
                pivot: &BTreeMap<usize, Coef>,
                skip: usize,
                seen: &mut dyn FnMut(usize, bool)| {
        for (&l, pl) in pivot {
            if l == skip {
                continue;
            }
            let product = dom.mul(f, pl);
            match row.get(&l) {
                Some(old) => {
                    let v = dom.sub(old, &product);
                    if v.is_zero() {
                        row.remove(&l);
                        seen(l, false);
                    } else {
                        row.insert(l, v);
                    }
                }
                None => {
                    row.insert(l, dom.neg(&product));
                    seen(l, true);
                }
            }
        }
    };
    while let Some(mut ai) = arows.pop() {
        ai.retain(|j, _| !reduced[*j]);
        let cancel: Vec<usize> = ai.keys().copied().filter(|&j| nonreduced[j]).collect();
        for j in cancel {
            let aij = ai.remove(&j).expect("pivot column present");
            let aj = pivot_rows[j].as_ref().expect("pivot row");
            axpy(&mut ai, &aij, aj, j, &mut |_, _| {});
        }
        let Some((&j, aij)) = ai.iter().next() else {
            continue;
        };
        let inv = dom.exquo(&dom.one(), aij).map_err(poly_err)?;
        for value in ai.values_mut() {
            *value = dom.mul(value, &inv);
        }
        for k in std::mem::take(&mut nonzero_columns[j]) {
            let ak = pivot_rows[k].as_mut().expect("pivot row");
            let akj = ak.remove(&j).expect("nonzero column");
            axpy(ak, &akj, &ai, j, &mut |l, nonzero| {
                if nonzero {
                    nonzero_columns[l].insert(k);
                } else {
                    nonzero_columns[l].remove(&k);
                }
            });
            if ak.len() == 1 {
                reduced[k] = true;
                nonreduced[k] = false;
            }
        }
        if ai.len() == 1 {
            reduced[j] = true;
        } else {
            nonreduced[j] = true;
            for &l in ai.keys() {
                if l != j {
                    nonzero_columns[l].insert(j);
                }
            }
        }
        pivot_rows[j] = Some(ai);
    }
    let pivots: Vec<usize> = (0..ncols).filter(|&j| pivot_rows[j].is_some()).collect();
    for (slot, &j) in rows.iter_mut().zip(&pivots) {
        *slot = pivot_rows[j].take().expect("pivot row");
    }
    Ok(pivots)
}

/// The Mersenne prime `2^61 - 1`.
const P: u64 = (1 << 61) - 1;

fn mul_mod(a: u64, b: u64) -> u64 {
    (u128::from(a) * u128::from(b) % u128::from(P)) as u64
}

fn inv_mod(a: u64) -> u64 {
    let (mut base, mut e, mut acc) = (a, P - 2, 1);
    while e > 0 {
        if e & 1 == 1 {
            acc = mul_mod(acc, base);
        }
        base = mul_mod(base, base);
        e >>= 1;
    }
    acc
}

/// The residue of a rational modulo `P`, unless `P` divides its
/// denominator.
fn rat_mod(c: &Coef) -> Option<u64> {
    let Coef::Rat(q) = c else {
        return None;
    };
    let residue = |n: &num_bigint::BigInt| -> u64 {
        let m = (n.magnitude() % P)
            .to_u64_digits()
            .first()
            .copied()
            .unwrap_or(0);
        if n.sign() == num_bigint::Sign::Minus && m != 0 {
            P - m
        } else {
            m
        }
    };
    let d = residue(q.denom());
    (d != 0).then(|| mul_mod(residue(q.numer()), inv_mod(d)))
}

/// Whether every column of the matrix is a pivot column modulo `P`:
/// forward elimination over GF(P) on sorted sparse rows, pivoting on the
/// shortest candidate row.
fn full_column_rank_mod_p(rows: &[BTreeMap<usize, Coef>], ncols: usize) -> bool {
    let mut active: Vec<Vec<(usize, u64)>> = Vec::with_capacity(rows.len());
    for row in rows {
        let mut out = Vec::with_capacity(row.len());
        for (&j, c) in row {
            match rat_mod(c) {
                Some(0) => {}
                Some(v) => out.push((j, v)),
                None => return false,
            }
        }
        if !out.is_empty() {
            active.push(out);
        }
    }
    for col in 0..ncols {
        let Some(p) = (0..active.len())
            .filter(|&i| active[i][0].0 == col)
            .min_by_key(|&i| active[i].len())
        else {
            return false;
        };
        let pivot = active.swap_remove(p);
        let inv = inv_mod(pivot[0].1);
        active.retain_mut(|row| {
            if row[0].0 != col {
                return true;
            }
            let f = P - mul_mod(row[0].1, inv);
            *row = axpy_mod(&row[1..], f, &pivot[1..]);
            !row.is_empty()
        });
    }
    true
}

/// `a + f*b` modulo `P` on sorted sparse rows, dropping zeros.
fn axpy_mod(a: &[(usize, u64)], f: u64, b: &[(usize, u64)]) -> Vec<(usize, u64)> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut k) = (0, 0);
    while i < a.len() || k < b.len() {
        let (j, v) = match (a.get(i), b.get(k)) {
            (Some(&(ja, va)), Some(&(jb, _))) if ja < jb => {
                i += 1;
                (ja, va)
            }
            (Some(&(ja, va)), Some(&(jb, vb))) if ja == jb => {
                i += 1;
                k += 1;
                (ja, (va + mul_mod(f, vb)) % P)
            }
            (_, Some(&(jb, vb))) => {
                k += 1;
                (jb, mul_mod(f, vb))
            }
            (Some(&(ja, va)), None) => {
                i += 1;
                (ja, va)
            }
            (None, None) => unreachable!(),
        };
        if v != 0 {
            out.push((j, v));
        }
    }
    out
}

#[cfg(test)]
#[path = "sparse/tests.rs"]
mod tests;
