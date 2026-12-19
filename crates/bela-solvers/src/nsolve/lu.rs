//! mpmath's `lu_solve` for a square system: `LU_decomp` with its scaled
//! partial pivoting, then `L_solve` and `U_solve`, at the precision plus
//! ten bits.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::mpf::{self as mp, Mpf, Rnd};

use super::mpnum::{MpN, pow2};
use crate::error::{Error, Result};

fn singular() -> Error {
    Error::ZeroDivision("matrix is numerically singular".into())
}

/// `fsum(xs, absolute=absolute)` of numbers already made real.
fn fsum(xs: &[Mpf], prec: i64, absolute: bool) -> Mpf {
    mp::mpf_sum(xs, prec, Rnd::Nearest, absolute)
}

/// `fsum(..., absolute=1)` of the column `j` (`mnorm`'s column sum).
fn abs_sum(xs: &[&MpN], prec: i64) -> Mpf {
    let vals: Vec<Mpf> = xs.iter().map(|x| x.abs(prec)).collect();
    fsum(&vals, prec, true)
}

/// `LU_decomp(A)`: the factors in place and the pivot rows.
fn lu_decomp(a: &mut [Vec<MpN>], prec: i64) -> Result<Vec<usize>> {
    let n = a.len();
    // `mnorm(A, 1)`: the largest column sum
    let mut norm1: Option<Mpf> = None;
    for j in 0..n {
        let col: Vec<&MpN> = a.iter().map(|row| &row[j]).collect();
        let s = abs_sum(&col, prec);
        norm1 = Some(match norm1 {
            Some(m) if mp::mpf_cmp(&s, &m) != 1 => m,
            _ => s,
        });
    }
    let eps = pow2(1 - prec);
    let tol = mp::mpf_abs(
        &mp::mpf_mul(&norm1.unwrap_or_else(Mpf::zero), &eps, prec, Rnd::Nearest),
        prec,
        Rnd::Nearest,
    );
    let mut p = vec![0usize; n.saturating_sub(1)];
    for j in 0..n.saturating_sub(1) {
        let mut biggest: Option<Mpf> = None;
        let mut pj: Option<usize> = None;
        for (k, row) in a.iter().enumerate().skip(j) {
            let terms: Vec<Mpf> = row[j..].iter().map(|x| x.abs(prec)).collect();
            let s = fsum(&terms, prec, false);
            if mp::mpf_le(&s, &tol) {
                return Err(singular());
            }
            let inv = mp::mpf_div(&Mpf::one(), &s, prec, Rnd::Nearest).map_err(|_| singular())?;
            let current = mp::mpf_mul(&inv, &row[j].abs(prec), prec, Rnd::Nearest);
            let bigger = match &biggest {
                None => mp::mpf_gt(&current, &Mpf::zero()),
                Some(b) => mp::mpf_gt(&current, b),
            };
            if bigger {
                biggest = Some(current);
                pj = Some(k);
            }
        }
        let pj = pj.ok_or_else(singular)?;
        p[j] = pj;
        a.swap(j, pj);
        if mp::mpf_le(&a[j][j].abs(prec), &tol) {
            return Err(singular());
        }
        for i in j + 1..n {
            a[i][j] = a[i][j].div(&a[j][j], prec)?;
            for k in j + 1..n {
                let t = a[i][j].mul(&a[j][k], prec);
                a[i][k] = a[i][k].sub(&t, prec);
            }
        }
    }
    if n > 0 && mp::mpf_le(&a[n - 1][n - 1].abs(prec), &tol) {
        return Err(singular());
    }
    Ok(p)
}

/// `lu_solve(A, b)` for a square `A`.
pub fn lu_solve(a: &[Vec<MpN>], b: &[MpN], prec: i64) -> Result<Vec<MpN>> {
    let prec = prec + 10;
    let n = a.len();
    if a.iter().any(|r| r.len() != n) {
        return Err(Error::NotImplemented(
            "nsolve of an overdetermined system (least squares)".into(),
        ));
    }
    let mut lu = a.to_vec();
    let p = lu_decomp(&mut lu, prec)?;
    // `L_solve`
    let mut y = b.to_vec();
    for (k, &pk) in p.iter().enumerate() {
        y.swap(k, pk);
    }
    for i in 1..n {
        for j in 0..i {
            let t = lu[i][j].mul(&y[j], prec);
            y[i] = y[i].sub(&t, prec);
        }
    }
    // `U_solve`
    let mut x = y;
    for i in (0..n).rev() {
        for j in i + 1..n {
            let t = lu[i][j].mul(&x[j], prec);
            x[i] = x[i].sub(&t, prec);
        }
        x[i] = x[i].div(&lu[i][i], prec)?;
    }
    Ok(x)
}
