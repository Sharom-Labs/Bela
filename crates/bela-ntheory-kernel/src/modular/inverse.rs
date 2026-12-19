//! Modular inverses of integers and of integer matrices.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};

/// The inverse of `a` modulo `m` in `[0, |m|)`, or `None` when
/// `gcd(a, m) != 1` or `m == 0` (gmpy's `invert`).
pub fn invert(a: &BigInt, m: &BigInt) -> Option<BigInt> {
    let m = m.abs();
    if m.is_zero() {
        return None;
    }
    if m.is_one() {
        return Some(BigInt::zero());
    }
    let g = a.mod_floor(&m).extended_gcd(&m);
    g.gcd.is_one().then(|| g.x.mod_floor(&m))
}

/// The inverse modulo `m >= 1` of the `n x n` integer matrix `a` (row
/// major), with entries in `[0, m)`, or `None` when its determinant isn't
/// a unit mod `m` (`Matrix.inv_mod`).
///
/// Gauss-Jordan elimination over `Z/m`: in each column, Euclid's algorithm
/// on the rows (unimodular row operations) leaves the gcd of the column as
/// the pivot, which is a unit exactly when the matrix is invertible.
pub fn matrix_inv_mod(a: &[BigInt], n: usize, m: &BigInt) -> Option<Vec<BigInt>> {
    let mut r: Vec<Vec<BigInt>> = (0..n)
        .map(|i| {
            let mut row: Vec<BigInt> = a[i * n..(i + 1) * n]
                .iter()
                .map(|x| x.mod_floor(m))
                .collect();
            row.extend((0..n).map(|j| BigInt::from(u8::from(i == j))));
            row
        })
        .collect();
    // row[dst] -= q * row[src] (mod m)
    let sub = |r: &mut [Vec<BigInt>], dst: usize, src: usize, q: &BigInt| {
        let s = r[src].clone();
        for (x, y) in r[dst].iter_mut().zip(&s) {
            *x = (&*x - q * y).mod_floor(m);
        }
    };
    for c in 0..n {
        loop {
            let piv = (c..n)
                .filter(|&i| !r[i][c].is_zero())
                .min_by(|&i, &j| r[i][c].cmp(&r[j][c]))?;
            r.swap(c, piv);
            let mut done = true;
            for i in c + 1..n {
                if !r[i][c].is_zero() {
                    let q = &r[i][c] / &r[c][c];
                    sub(&mut r, i, c, &q);
                    done &= r[i][c].is_zero();
                }
            }
            if done {
                break;
            }
        }
        let inv = invert(&r[c][c], m)?;
        for x in &mut r[c] {
            *x = (&*x * &inv).mod_floor(m);
        }
        for i in 0..n {
            if i != c && !r[i][c].is_zero() {
                let q = r[i][c].clone();
                sub(&mut r, i, c, &q);
            }
        }
    }
    Some(
        r.into_iter()
            .flat_map(|row| row.into_iter().skip(n))
            .collect(),
    )
}

#[cfg(test)]
#[path = "inverse/tests.rs"]
mod tests;
