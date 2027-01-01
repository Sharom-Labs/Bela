//! Linear relations: with constant coefficients between elements of a tower,
//! and with rational ones.
use std::collections::BTreeMap;

use bela_polys::rings::SPoly;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use super::field::{El, R, exact_quotient, gaussian, lcm};

/// The vectors `c` of constants with `sum(c[i]*columns[i][j]) = 0` for every
/// `j`: a basis of them. The generators of `monomials` are the ones that
/// aren't constants; they are algebraically independent, so a sum is zero
/// only where the coefficient of each of their products is.
pub(super) fn constant_relations(columns: &[Vec<El>], monomials: &[usize]) -> R<Vec<Vec<El>>> {
    let n = columns.len();
    let Some(ring) = columns.iter().flatten().next().map(|e| e.ring().clone()) else {
        return Err("a system without a ring");
    };
    let mut rows: Vec<Vec<El>> = vec![];
    for j in 0..columns[0].len() {
        let mut common = SPoly::one(&ring);
        for c in columns {
            common = lcm(&common, c[j].denom())?;
        }
        let mut found: BTreeMap<Vec<usize>, Vec<SPoly>> = BTreeMap::new();
        for (i, column) in columns.iter().enumerate() {
            let e = &column[j];
            let p = e.numer().mul(&exact_quotient(&common, e.denom())?);
            for (m, c) in p.terms.iter() {
                let key = monomials.iter().map(|&v| m[v]).collect();
                let mut rest = m.clone();
                monomials.iter().for_each(|&v| rest[v] = 0);
                let row = found
                    .entry(key)
                    .or_insert_with(|| vec![SPoly::zero(&ring); n]);
                row[i].iadd_term(rest, c.clone());
            }
        }
        for row in found.into_values() {
            rows.push(row.into_iter().map(El::poly).collect::<R<_>>()?);
        }
    }
    nullspace(rows, n, &ring)
}

fn nullspace(
    mut rows: Vec<Vec<El>>,
    n: usize,
    ring: &std::sync::Arc<bela_polys::rings::PolyRing>,
) -> R<Vec<Vec<El>>> {
    let mut pivots: Vec<usize> = vec![];
    for column in 0..n {
        let r = pivots.len();
        let Some(at) = (r..rows.len()).find(|&i| !rows[i][column].is_zero()) else {
            continue;
        };
        rows.swap(r, at);
        let inverse = rows[r][column].inverse()?;
        for e in &mut rows[r] {
            *e = e.mul(&inverse)?;
        }
        let pivot = rows[r].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            if i == r || row[column].is_zero() {
                continue;
            }
            let k = row[column].clone();
            for (e, p) in row.iter_mut().zip(&pivot) {
                *e = e.sub(&k.mul(p)?)?;
            }
        }
        pivots.push(column);
    }
    let free = (0..n).filter(|c| !pivots.contains(c));
    Ok(free
        .map(|f| {
            let mut v = vec![El::zero(ring); n];
            v[f] = El::one(ring);
            for (r, &p) in pivots.iter().enumerate() {
                v[p] = rows[r][f].neg();
            }
            v
        })
        .collect())
}

/// Rational numbers `q` with `target = sum(q[i]*terms[i])`.
pub(super) enum Combination {
    None,
    One(Vec<BigRational>),
    /// The terms have a relation themselves.
    Many,
}

pub(super) fn rational_combination(target: &El, terms: &[El]) -> R<Combination> {
    let ring = target.ring();
    let mut common = target.denom().clone();
    for e in terms {
        common = lcm(&common, e.denom())?;
    }
    let n = terms.len();
    // Every product of generators gives two equations, real and imaginary.
    let mut found: BTreeMap<Vec<usize>, [Vec<BigRational>; 2]> = BTreeMap::new();
    for (i, e) in terms.iter().chain([target]).enumerate() {
        let p = e.numer().mul(&exact_quotient(&common, e.denom())?);
        debug_assert_eq!(p.ring, *ring);
        for (m, c) in p.terms.iter() {
            let (re, im) = gaussian(c).ok_or("a coefficient isn't a number")?;
            let rows = found
                .entry(m.clone())
                .or_insert_with(|| [0, 1].map(|_| vec![BigRational::zero(); n + 1]));
            rows[0][i] = re;
            rows[1][i] = im;
        }
    }
    let mut rows: Vec<Vec<BigRational>> = found.into_values().flatten().collect();
    let mut rank = 0;
    for column in 0..=n {
        let Some(at) = (rank..rows.len()).find(|&i| !rows[i][column].is_zero()) else {
            if column < n {
                return Ok(without_unique(&rows, n));
            }
            continue;
        };
        if column == n {
            return Ok(Combination::None);
        }
        rows.swap(rank, at);
        let inverse = BigRational::one() / &rows[rank][column];
        rows[rank].iter_mut().for_each(|e| *e *= &inverse);
        let pivot = rows[rank].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            if i != rank && !row[column].is_zero() {
                let k = row[column].clone();
                row.iter_mut().zip(&pivot).for_each(|(e, p)| *e -= &k * p);
            }
        }
        rank += 1;
    }
    Ok(Combination::One(
        rows[..n].iter().map(|r| r[n].clone()).collect(),
    ))
}

/// The terms are dependent, but there may still be no combination.
fn without_unique(rows: &[Vec<BigRational>], n: usize) -> Combination {
    let mut rows = rows.to_vec();
    let mut rank = 0;
    for column in 0..n {
        let Some(at) = (rank..rows.len()).find(|&i| !rows[i][column].is_zero()) else {
            continue;
        };
        rows.swap(rank, at);
        let pivot = rows[rank].clone();
        for row in rows.iter_mut().skip(rank + 1) {
            if !row[column].is_zero() {
                let k = &row[column] / &pivot[column];
                row.iter_mut().zip(&pivot).for_each(|(e, p)| *e -= &k * p);
            }
        }
        rank += 1;
    }
    if rows[rank..].iter().any(|r| !r[n].is_zero()) {
        Combination::None
    } else {
        Combination::Many
    }
}
