//! `mpmath.eig`: the eigenvalues and right eigenvectors of a square matrix
//! by Hessenberg reduction and the shifted QR algorithm
//! (`mpmath/matrices/eigen.py`), on Python-level numbers so that the
//! `mpf`/`mpc` types and roundings are mpmath's.
//!
//! A port of mpmath 1.3.0 (Copyright (c) Fredrik Johansson and mpmath
//! contributors, BSD-3-Clause).

use super::ctx::{Er, R, RND, prec};
use super::elem::{ldexp, sqrt};
use super::elem_extra::conj;
use super::value::V;
use crate::mpf::{MpError, Mpf, mpf_hypot, mpf_mul, mpf_neg, mpf_sum, prec_to_dps};

/// An `mpmath.matrix`: zero entries are not stored, so a value that is
/// zero (an `mpc` included) reads back as the `mpf` zero.
#[derive(Clone)]
pub(crate) struct Mat {
    pub rows: usize,
    pub cols: usize,
    d: Vec<V>,
}

impl Mat {
    pub(crate) fn zeros(rows: usize, cols: usize) -> Mat {
        Mat {
            rows,
            cols,
            d: vec![V::zero(); rows * cols],
        }
    }

    pub(crate) fn eye(n: usize) -> Mat {
        let mut m = Mat::zeros(n, n);
        for i in 0..n {
            m.set(i, i, V::one());
        }
        m
    }

    pub(crate) fn get(&self, i: usize, j: usize) -> V {
        self.d[i * self.cols + j].clone()
    }

    /// `A[i, j] = value` (converted; a zero is dropped).
    pub(crate) fn set(&mut self, i: usize, j: usize, v: V) {
        let v = v.cv();
        self.d[i * self.cols + j] = if v.truthy() { v } else { V::zero() };
    }

    /// `A * B` (each entry a `ctx.fdot`).
    fn matmul(&self, b: &Mat) -> Mat {
        let mut out = Mat::zeros(self.rows, b.cols);
        for i in 0..self.rows {
            for j in 0..b.cols {
                let v = fdot((0..b.rows).map(|k| (self.get(i, k), b.get(k, j))));
                out.set(i, j, v);
            }
        }
        out
    }
}

/// `ctx.fdot(pairs)`: the exact sum of the products, rounded once.
fn fdot(pairs: impl Iterator<Item = (V, V)>) -> V {
    let mut real: Vec<Mpf> = vec![];
    let mut imag: Vec<Mpf> = vec![];
    for (a, b) in pairs {
        match (a.cv(), b.cv()) {
            (V::R(a), V::R(b)) => real.push(mpf_mul(&a, &b, 0, RND)),
            (V::R(a), V::C(b)) => {
                real.push(mpf_mul(&a, &b.0, 0, RND));
                imag.push(mpf_mul(&a, &b.1, 0, RND));
            }
            (V::C(a), V::R(b)) => {
                real.push(mpf_mul(&a.0, &b, 0, RND));
                imag.push(mpf_mul(&a.1, &b, 0, RND));
            }
            (V::C(a), V::C(b)) => {
                real.push(mpf_mul(&a.0, &b.0, 0, RND));
                real.push(mpf_neg(&mpf_mul(&a.1, &b.1, 0, RND), 0, RND));
                imag.push(mpf_mul(&a.0, &b.1, 0, RND));
                imag.push(mpf_mul(&a.1, &b.0, 0, RND));
            }
            _ => unreachable!("converted"),
        }
    }
    let p = prec();
    let s = mpf_sum(&real, p, RND, false);
    if imag.is_empty() {
        V::R(s)
    } else {
        V::C((s, mpf_sum(&imag, p, RND, false)))
    }
}

fn hypot(x: &V, y: &V) -> R<V> {
    let (x, y) = (x.mpf().expect("real"), y.mpf().expect("real"));
    Ok(V::R(mpf_hypot(&x, &y, prec(), RND)?))
}

/// Python's `max(a, b)`: `a` unless `b > a`.
fn pymax(a: V, b: V) -> V {
    if b.gt(&a) { b } else { a }
}

fn hessenberg_reduce_0(a: &mut Mat, t: &mut Mat) -> R<()> {
    let n = a.rows;
    if n <= 2 {
        return Ok(());
    }
    for i in (2..n).rev() {
        let mut scale = V::int(0);
        for k in 0..i {
            // `scale += x + y` adds the sum.
            scale = scale + (a.get(i, k).re().abs() + a.get(i, k).im().abs());
        }
        let mut scale_inv = V::int(0);
        if !scale.eqi(0) {
            scale_inv = V::int(1).div(&scale)?;
        }
        if scale.eqi(0) || scale_inv.isinf() {
            t.set(i, 0, V::int(0));
            a.set(i, i - 1, V::int(0));
            continue;
        }
        let mut h = V::int(0);
        for k in 0..i {
            a.set(i, k, a.get(i, k) * &scale_inv);
            let rr = a.get(i, k).re();
            let ii = a.get(i, k).im();
            h = h + (&rr * &rr + &ii * &ii);
        }
        let ff_ = a.get(i, i - 1);
        let f = ff_.abs();
        let g = sqrt(&h)?;
        a.set(i, i - 1, -&g * &scale);
        if f.eqi(0) {
            t.set(i, 0, g.clone());
        } else {
            let ff = ff_.div(&f)?;
            t.set(i, 0, &ff_ + &g * &ff);
            a.set(i, i - 1, a.get(i, i - 1) * &ff);
        }
        h = h + &g * &f;
        h = V::int(1).div(&sqrt(&h)?)?;
        t.set(i, 0, t.get(i, 0) * &h);
        for k in 0..i - 1 {
            a.set(i, k, a.get(i, k) * &h);
        }
        for j in 0..i {
            let mut g = conj(&t.get(i, 0))? * a.get(j, i - 1);
            for k in 0..i - 1 {
                g = g + conj(&a.get(i, k))? * a.get(j, k);
            }
            a.set(j, i - 1, a.get(j, i - 1) - &g * t.get(i, 0));
            for k in 0..i - 1 {
                a.set(j, k, a.get(j, k) - &g * a.get(i, k));
            }
        }
        for j in 0..n {
            let mut g = t.get(i, 0) * a.get(i - 1, j);
            for k in 0..i - 1 {
                g = g + a.get(i, k) * a.get(k, j);
            }
            a.set(i - 1, j, a.get(i - 1, j) - &g * conj(&t.get(i, 0))?);
            for k in 0..i - 1 {
                a.set(k, j, a.get(k, j) - &g * conj(&a.get(i, k))?);
            }
        }
    }
    Ok(())
}

fn hessenberg_reduce_1(a: &mut Mat, t: &Mat) -> R<()> {
    let n = a.rows;
    if n == 1 {
        a.set(0, 0, V::int(1));
        return Ok(());
    }
    a.set(0, 0, V::int(1));
    a.set(1, 1, V::int(1));
    a.set(0, 1, V::int(0));
    a.set(1, 0, V::int(0));
    for i in 2..n {
        if !t.get(i, 0).eqi(0) {
            for j in 0..i {
                let mut g = t.get(i, 0) * a.get(i - 1, j);
                for k in 0..i - 1 {
                    g = g + a.get(i, k) * a.get(k, j);
                }
                a.set(i - 1, j, a.get(i - 1, j) - &g * conj(&t.get(i, 0))?);
                for k in 0..i - 1 {
                    a.set(k, j, a.get(k, j) - &g * conj(&a.get(i, k))?);
                }
            }
        }
        a.set(i, i, V::int(1));
        for j in 0..i {
            a.set(j, i, V::int(0));
            a.set(i, j, V::int(0));
        }
    }
    Ok(())
}

/// The Givens rotation of `(c, s)`: `(c/v, s/v)`, or `(1, 0)` for zero.
fn givens(c: V, s: V) -> R<(V, V, V)> {
    let v = hypot(&hypot(&c.re(), &c.im())?, &hypot(&s.re(), &s.im())?)?;
    if v.eqi(0) {
        Ok((V::int(1), V::int(1), V::int(0)))
    } else {
        Ok((v.clone(), c.div(&v)?, s.div(&v)?))
    }
}

fn qr_step(n0: usize, n1: usize, a: &mut Mat, q: &mut Option<Mat>, shift: &V) -> R<()> {
    let n = a.rows;
    let (_, c, s) = givens(a.get(n0, n0) - shift, a.get(n0 + 1, n0))?;
    let (cc, cs) = (conj(&c)?, conj(&s)?);
    for k in n0..n {
        let (x, y) = (a.get(n0, k), a.get(n0 + 1, k));
        a.set(n0, k, &cc * &x + &cs * &y);
        a.set(n0 + 1, k, &c * &y - &s * &x);
    }
    for k in 0..n1.min(n0 + 3) {
        let (x, y) = (a.get(k, n0), a.get(k, n0 + 1));
        a.set(k, n0, &c * &x + &s * &y);
        a.set(k, n0 + 1, &cc * &y - &cs * &x);
    }
    if let Some(q) = q {
        for k in 0..n {
            let (x, y) = (q.get(k, n0), q.get(k, n0 + 1));
            q.set(k, n0, &c * &x + &s * &y);
            q.set(k, n0 + 1, &cc * &y - &cs * &x);
        }
    }
    for j in n0..n1.saturating_sub(2) {
        let (c, s) = (a.get(j + 1, j), a.get(j + 2, j));
        let v = hypot(&hypot(&c.re(), &c.im())?, &hypot(&s.re(), &s.im())?)?;
        let (c, s) = if v.eqi(0) {
            a.set(j + 1, j, V::int(0));
            (V::int(1), V::int(0))
        } else {
            a.set(j + 1, j, v.clone());
            (c.div(&v)?, s.div(&v)?)
        };
        a.set(j + 2, j, V::int(0));
        let (cc, cs) = (conj(&c)?, conj(&s)?);
        for k in j + 1..n {
            let (x, y) = (a.get(j + 1, k), a.get(j + 2, k));
            a.set(j + 1, k, &cc * &x + &cs * &y);
            a.set(j + 2, k, &c * &y - &s * &x);
        }
        for k in 0..n1.min(j + 4) {
            let (x, y) = (a.get(k, j + 1), a.get(k, j + 2));
            a.set(k, j + 1, &c * &x + &s * &y);
            a.set(k, j + 2, &cc * &y - &cs * &x);
        }
        if let Some(q) = q {
            for k in 0..n {
                let (x, y) = (q.get(k, j + 1), q.get(k, j + 2));
                q.set(k, j + 1, &c * &x + &s * &y);
                q.set(k, j + 2, &cc * &y - &cs * &x);
            }
        }
    }
    Ok(())
}

fn hessenberg_qr(a: &mut Mat, q: &mut Option<Mat>) -> R<()> {
    let n = a.rows;
    let mut norm = V::int(0);
    for x in 0..n {
        for y in 0..(x + 2).min(n) {
            norm = norm + (a.get(y, x).re().pow(&V::int(2))? + a.get(y, x).im().pow(&V::int(2))?);
        }
    }
    let norm = sqrt(&norm)?.div(&V::int(n as i64))?;
    if norm.eqi(0) {
        return Ok(());
    }
    let mut n0 = 0;
    let mut n1 = n;
    let eps = V::eps().div(&V::int(100 * n as i64))?;
    let maxits = prec_to_dps(prec()) * 4;
    let mut its = 0;
    loop {
        let mut k = n0;
        while k + 1 < n1 {
            let mut s = a.get(k, k).re().abs()
                + a.get(k, k).im().abs()
                + a.get(k + 1, k + 1).re().abs()
                + a.get(k + 1, k + 1).im().abs();
            if s.lt(&(&eps * &norm)) {
                s = norm.clone();
            }
            if a.get(k + 1, k).abs().lt(&(&eps * &s)) {
                break;
            }
            k += 1;
        }
        if k + 1 < n1 {
            a.set(k + 1, k, V::int(0));
            n0 = k + 1;
            its = 0;
            if n0 + 1 >= n1 {
                n0 = 0;
                n1 = k + 1;
                if n1 < 2 {
                    return Ok(());
                }
            }
        } else {
            let shift = if its % 30 == 10 {
                a.get(n1 - 1, n1 - 2)
            } else if its % 30 == 20 {
                a.get(n1 - 1, n1 - 2).abs()
            } else if its % 30 == 29 {
                norm.clone()
            } else {
                let t = a.get(n1 - 2, n1 - 2) + a.get(n1 - 1, n1 - 1);
                let s = (a.get(n1 - 1, n1 - 1) - a.get(n1 - 2, n1 - 2)).pow(&V::int(2))?
                    + 4 * a.get(n1 - 1, n1 - 2) * a.get(n1 - 2, n1 - 1);
                let s = if s.re().gti(0) {
                    sqrt(&s)?
                } else {
                    sqrt(&-s)? * V::j()
                };
                let av = (&t + &s).div(&V::int(2))?;
                let bv = (&t - &s).div(&V::int(2))?;
                let last = a.get(n1 - 1, n1 - 1);
                if (&last - &av).abs().gt(&(&last - &bv).abs()) {
                    bv
                } else {
                    av
                }
            };
            its += 1;
            qr_step(n0, n1, a, q, &shift)?;
            if its > maxits {
                return Err(Er::Mp(MpError::Value("qr: failed to converge")));
            }
        }
    }
}

fn eig_tr_r(a: &Mat) -> R<Mat> {
    let n = a.rows;
    let mut er = Mat::eye(n);
    let eps = V::eps();
    let unfl = ldexp(&V::one(), -prec() * 30);
    let smlnum = &unfl * V::int(n as i64).div(&eps)?;
    let simin = V::int(1).div(&sqrt(&eps)?)?;
    let mut rmax = V::int(1);
    for i in 1..n {
        let s = a.get(i, i);
        let smin = pymax(&eps * s.abs(), smlnum.clone());
        for j in (0..i).rev() {
            let mut r = V::int(0);
            for k in j + 1..=i {
                r = r + a.get(j, k) * er.get(k, i);
            }
            let mut t = a.get(j, j) - &s;
            if t.abs().lt(&smin) {
                t = smin.clone();
            }
            let r = (-r).div(&t)?;
            er.set(j, i, r.clone());
            rmax = pymax(rmax, r.abs());
            if rmax.gt(&simin) {
                for k in j..=i {
                    er.set(k, i, er.get(k, i).div(&rmax)?);
                }
                rmax = V::int(1);
            }
        }
        if !rmax.eqi(1) {
            for k in 0..=i {
                er.set(k, i, er.get(k, i).div(&rmax)?);
            }
        }
    }
    Ok(er)
}

/// `ctx.eig(A)`: the eigenvalues and the matrix of right eigenvectors.
pub(crate) fn eig(a: &Mat) -> R<(Vec<V>, Mat)> {
    let n = a.rows;
    if n == 1 {
        let mut one = Mat::zeros(1, 1);
        one.set(0, 0, V::int(1));
        return Ok((vec![a.get(0, 0)], one));
    }
    let mut a = a.clone();
    let mut t = Mat::zeros(n, 1);
    hessenberg_reduce_0(&mut a, &mut t)?;
    let mut q = a.clone();
    hessenberg_reduce_1(&mut q, &t)?;
    for x in 0..n {
        for y in x + 2..n {
            a.set(y, x, V::int(0));
        }
    }
    let mut q = Some(q);
    hessenberg_qr(&mut a, &mut q)?;
    let e: Vec<V> = (0..n).map(|i| a.get(i, i)).collect();
    let er = eig_tr_r(&a)?;
    let er = q.expect("computed").matmul(&er);
    Ok((e, er))
}
