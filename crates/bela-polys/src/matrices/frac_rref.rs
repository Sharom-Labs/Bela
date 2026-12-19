//! The reduced row echelon form over a rational function field `K(t)`,
//! computed fraction-free over `K[t]`.
//!
//! Scaling a row by a nonzero element leaves the RREF unchanged, so each
//! row is first multiplied by the lcm of its denominators. Bareiss's
//! Gauss-Jordan elimination ([`irref_den`]) then works over `K[t]` with
//! exact divisions only, and every entry is divided by the common
//! denominator once at the end. The RREF over a field is unique, so the
//! result, pivots included, is the one field arithmetic gives, without a
//! polynomial gcd after every coefficient operation.
//!
//! Sparse matrices (fewer than half the entries nonzero, as in the Risch
//! algorithm's linear systems) use [`sparse_rref`] instead: the row order
//! of SymPy's sparse `sdm_irref`, fraction-free, with each changed row
//! divided by the gcd of its entries.

use std::sync::Arc;

use super::dense::irref_den;
use crate::domain::{Coef, Dom, PResult};
use crate::fields::Fraction;
use crate::rings::SPoly;

/// The RREF of the row-major `rows x cols` matrix `entries` over `dom`
/// and its pivot columns, when `dom` is a fraction field over `ZZ[t]` or
/// `QQ[t]` holding machine-word fractions; `None` otherwise.
pub fn frac_field_rref(
    entries: &[Coef],
    rows: usize,
    cols: usize,
    dom: &Dom,
) -> PResult<Option<(Vec<Coef>, Vec<usize>)>> {
    let Dom::Frac(ring) = dom else {
        return Ok(None);
    };
    if !matches!(ring.dom, Dom::ZZ | Dom::QQ) || rows == 0 || cols == 0 {
        return Ok(None);
    }
    let mut a = Vec::with_capacity(rows);
    let mut nonzero = 0;
    let mut fracs = Vec::new();
    for r in entries[..rows * cols].chunks_exact(cols) {
        let mut l = None;
        for (j, c) in r.iter().enumerate() {
            let Coef::Frac(q) = c else { return Ok(None) };
            if !Arc::ptr_eq(&q.ring, ring) && q.ring != *ring {
                return Ok(None);
            }
            if !q.numer.is_zero() {
                let denom = !q.denom.is_one();
                if denom {
                    l = Some(match l {
                        Some(l) => SPoly::lcm(&l, &q.denom)?,
                        None => q.denom.clone(),
                    });
                }
                fracs.push((j, q, denom));
            }
        }
        let mut row = Row::with_capacity(fracs.len());
        for (j, q, denom) in fracs.drain(..) {
            let p = match &l {
                None => q.numer.clone(),
                Some(l) if !denom => q.numer.mul(l),
                Some(l) if *l == q.denom => q.numer.clone(),
                Some(l) => q.numer.mul(&l.exquo(&q.denom)?),
            };
            row.push((j, p));
        }
        nonzero += row.len();
        a.push(row);
    }
    // Most Risch rows hold one or two nonzeros and never need to be dense.
    // Bareiss stays for dense input.
    if 2 * nonzero < rows * cols {
        return sparse_rref(a, cols, dom).map(Some);
    }
    let pdom = Dom::Poly(ring.clone());
    let zero = pdom.zero();
    let mut a: Vec<_> = a
        .into_iter()
        .map(|r| {
            let mut row = vec![zero.clone(); cols];
            for (j, p) in r {
                row[j] = Coef::Poly(Arc::new(p));
            }
            row
        })
        .collect();
    let (denom, pivots) = match irref_den(&mut a, &pdom) {
        Ok(r) => r,
        Err(_) => return Ok(None),
    };
    let Coef::Poly(denom) = denom else {
        return Ok(None);
    };
    let zero = dom.zero();
    let mut out = Vec::with_capacity(rows * cols);
    for row in a {
        for c in row {
            let Coef::Poly(p) = c else { return Ok(None) };
            out.push(if p.is_zero() {
                zero.clone()
            } else {
                Coef::Frac(Arc::new(Fraction::new(
                    Arc::unwrap_or_clone(p),
                    (*denom).clone(),
                )?))
            });
        }
    }
    Ok(Some((out, pivots)))
}

/// A sparse row: its nonzero entries by increasing column.
type Row = Vec<(usize, SPoly)>;

/// `a*p - b*q` for sparse rows `p`, `q`.
fn combine(a: &SPoly, p: &Row, b: &SPoly, q: &Row, eliminated: usize) -> Row {
    let mut out = Vec::with_capacity(p.len() + q.len());
    let (mut i, mut j) = (0, 0);
    while i < p.len() || j < q.len() {
        let pc = p.get(i).map_or(usize::MAX, |e| e.0);
        let qc = q.get(j).map_or(usize::MAX, |e| e.0);
        let v = if pc < qc {
            i += 1;
            (pc, p[i - 1].1.mul(a))
        } else if qc < pc {
            j += 1;
            (qc, q[j - 1].1.mul(b).neg())
        } else {
            i += 1;
            j += 1;
            if pc == eliminated {
                continue;
            }
            (pc, p[i - 1].1.mul(a).sub(&q[j - 1].1.mul(b)))
        };
        if !v.1.is_zero() {
            out.push(v);
        }
    }
    out
}

/// The row divided by the gcd of its entries (any associate of it).
fn primitive_row(row: Row) -> PResult<Row> {
    if row.len() < 2 {
        let mut row = row;
        if let Some((_, p)) = row.first_mut()
            && !p.is_one()
        {
            *p = SPoly::one(&p.ring);
        }
        return Ok(row);
    }
    let mut order: Vec<usize> = (0..row.len()).collect();
    order.sort_by_key(|&i| row[i].1.terms.len());
    let mut g = row[order[0]].1.clone();
    for &i in &order[1..] {
        if g.is_ground() {
            break;
        }
        g = g.gcd(&row[i].1)?;
    }
    let row = if g.is_ground() {
        row
    } else {
        row.into_iter()
            .map(|(c, p)| Ok((c, p.exquo(&g)?)))
            .collect::<PResult<Row>>()?
    };
    // The ground content left over (integers over ZZ).
    let k = row[0].1.k().clone();
    let mut cont = k.zero();
    for (_, p) in &row {
        cont = k.gcd(&cont, &p.content());
        if k.is_one(&cont) {
            return Ok(row);
        }
    }
    if cont.is_zero() || k.is_one(&cont) {
        return Ok(row);
    }
    row.into_iter()
        .map(|(c, p)| Ok((c, p.quo_ground(&cont)?)))
        .collect()
}

/// `p - (p[col]/piv) * q` up to a nonzero factor, made primitive: the
/// fraction-free elimination of `col` from `p` by the pivot row `q`.
fn eliminate(p: &mut Row, q: &Row) -> PResult<()> {
    let (col, piv) = &q[0];
    if let Ok(i) = p.binary_search_by_key(col, |e| e.0) {
        let (_, a, b) = piv.cofactors(&p[i].1)?;
        *p = primitive_row(combine(&a, p, &b, q, *col))?;
    }
    Ok(())
}

/// Gauss-Jordan elimination of polynomial rows in the order of SymPy's
/// sparse `sdm_irref` (rows by decreasing leading column), fraction-free:
/// each new pivot row is reduced by the earlier ones, and the earlier ones
/// by it, with cross multiplication and then division by the row's
/// content, so entries stay the reduced form's numerators over a common
/// row denominator. Rows without the eliminated column are untouched.
/// Scaling rows leaves the RREF unchanged, and the RREF over a field is
/// unique, so dividing each pivot row by its pivot gives the field result.
fn sparse_rref(mut rows: Vec<Row>, cols: usize, dom: &Dom) -> PResult<(Vec<Coef>, Vec<usize>)> {
    let rows_n = rows.len();
    rows.retain(|r| !r.is_empty());
    for row in &mut rows {
        *row = primitive_row(std::mem::take(row))?;
    }
    rows.sort_by_key(|r| r[0].0);
    // The pivot is always the first entry: subtracting a later pivot row
    // cannot touch it, and an earlier pivot row has zero in this column.
    let mut pivot_rows: Vec<Row> = Vec::new();
    while let Some(mut ai) = rows.pop() {
        for pj in &pivot_rows {
            eliminate(&mut ai, pj)?;
        }
        if ai.is_empty() {
            continue;
        }
        for pk in &mut pivot_rows {
            eliminate(pk, &ai)?;
        }
        pivot_rows.push(ai);
    }
    pivot_rows.sort_by_key(|r| r[0].0);
    let mut out = vec![dom.zero(); rows_n * cols];
    let mut pivots = Vec::with_capacity(pivot_rows.len());
    let one = dom.one();
    for (i, row) in pivot_rows.into_iter().enumerate() {
        let mut row = row.into_iter();
        let (j, piv) = row.next().expect("pivot entry");
        out[i * cols + j] = one.clone();
        for (c, p) in row {
            out[i * cols + c] = Coef::Frac(Arc::new(Fraction::new(p, piv.clone())?));
        }
        pivots.push(j);
    }
    Ok((out, pivots))
}

#[cfg(test)]
#[path = "frac_rref_tests.rs"]
mod tests;
