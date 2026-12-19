//! mpmath's `quadosc(f, [a, b], period=period)` (`calculus/quadrature.py`)
//! and the `nsum` it sums the periods with: `adaptive_extrapolation` with
//! Richardson and Shanks extrapolation (`calculus/extrapolation.py`), for a
//! real integrand. `evalf(quad='osc')` uses it.
//!
//! Ported from mpmath, Copyright (c) Fredrik Johansson and mpmath
//! contributors, BSD-3-Clause.

use num_bigint::BigInt;
use bela_mp::mpf::{self as mp, Mpf, Rnd};
use bela_mp::quadrature::{QVal, quadgl};
use bela_ntheory::rng::PyRandom;

const RND: Rnd = Rnd::Nearest;

/// The real integrand at a point and a working precision.
type Integrand<'a, E> = dyn FnMut(&Mpf, i64) -> Result<QVal, E> + 'a;

/// `ctx.eps` at precision `p`.
fn eps(p: i64) -> Mpf {
    mp::mpf_shift(&Mpf::one(), 1 - p)
}

fn sub(a: &Mpf, b: &Mpf, p: i64) -> Mpf {
    mp::mpf_sub(a, b, p, RND)
}

fn abs(a: &Mpf) -> Mpf {
    mp::mpf_abs(a, 0, RND)
}

fn div(a: &Mpf, b: &Mpf, p: i64) -> Mpf {
    mp::mpf_div(a, b, p, RND).unwrap_or_else(|_| Mpf::nan())
}

/// `quadgl(f, [a, b])` of a real integrand at precision `p`: `None` for a
/// complex value.
fn quadgl_real<E>(f: &mut Integrand<'_, E>, a: &Mpf, b: &Mpf, p: i64) -> Result<Option<Mpf>, E> {
    let ((re, im), _) = quadgl(f, a, b, p)?;
    Ok(match im {
        Some(i) if !i.is_zero() => None,
        _ => Some(re),
    })
}

/// `quadosc(f, [a, b], period=period)` at precision `prec`; `None` where
/// bela doesn't follow (a complex integrand) or mpmath raises (a finite
/// interval).
pub(super) fn quadosc<E>(
    f: &mut Integrand<'_, E>,
    a: &Mpf,
    b: &Mpf,
    period: &Mpf,
    prec: i64,
) -> Result<Option<Mpf>, E> {
    if a.is_ninf() && b.is_inf() {
        let (Some(s1), Some(s2)) = (
            quadosc(f, a, &Mpf::zero(), period, prec)?,
            quadosc(f, &Mpf::zero(), b, period, prec)?,
        ) else {
            return Ok(None);
        };
        return Ok(Some(mp::mpf_add(&s1, &s2, prec, RND)));
    }
    if a.is_ninf() {
        let mut g = |x: &Mpf, p: i64| f(&mp::mpf_neg(x, 0, RND), p);
        let (na, nb) = (mp::mpf_neg(b, 0, RND), mp::mpf_neg(a, 0, RND));
        return quadosc(&mut g, &na, &nb, period, prec);
    }
    if !b.is_inf() {
        return Ok(None);
    }
    // zeros(n) = n*period/2
    let zeros = |n: &Mpf, p: i64| mp::mpf_shift(&mp::mpf_mul(n, period, p, RND), -1);
    let one = Mpf::one();
    let Some(s) = quadgl_real(f, a, &zeros(&one, prec), prec)? else {
        return Ok(None);
    };
    // nsum(term, [1, inf]): the terms k + 1 for k = 0, 1, ...
    let mut term = |k: i64, p: i64| -> Result<Option<Mpf>, E> {
        let n = mp::from_int(k + 1, 0, RND);
        let lo = zeros(&n, p);
        let hi = zeros(&mp::mpf_add(&n, &one, p, RND), p);
        quadgl_real(f, &lo, &hi, p)
    };
    let Some(t) = nsum(&mut term, prec, true)? else {
        return Ok(None);
    };
    Ok(Some(mp::mpf_add(&s, &t, prec, RND)))
}

/// `nsum(term, [a, inf])` at precision `prec` (`term(k, p)` the k-th term
/// at precision `p`): `adaptive_extrapolation` with `method='r+s'` (its
/// default), or `'richardson'` without `use_shanks`.
pub(super) fn nsum<E>(
    term: &mut dyn FnMut(i64, i64) -> Result<Option<Mpf>, E>,
    prec: i64,
    use_shanks: bool,
) -> Result<Option<Mpf>, E> {
    let tol = mp::mpf_shift(&eps(prec), -10);
    let maxterms = mp::prec_to_dps(prec) * 10;
    let p = (prec + 10) * 4;
    let (mut try_richardson, mut try_shanks) = (true, use_shanks);
    let mut last_richardson = Mpf::zero();
    let mut table: Vec<Vec<Mpf>> = vec![];
    let mut partial: Vec<Mpf> = vec![];
    let (mut index, mut step) = (0i64, 0i64);
    let mut best = Mpf::zero();
    let mut maxc = Mpf::one();
    let round = |v: &Mpf| mp::mpf_pos(v, prec, RND);
    loop {
        if index >= maxterms {
            break;
        }
        step += 10;
        let mut psum = partial.last().cloned().unwrap_or_else(Mpf::zero);
        for k in index..index + step {
            let Some(t) = term(k, p)? else {
                return Ok(None);
            };
            psum = mp::mpf_add(&psum, &t, p, RND);
            partial.push(psum.clone());
        }
        index += step;
        best = partial[partial.len() - 1].clone();
        let mut error = abs(&sub(&best, &partial[partial.len() - 2], p));
        if mp::mpf_le(&error, &tol) {
            return Ok(Some(round(&best)));
        }
        if try_richardson {
            let (value, c) = richardson(&partial, p);
            maxc = c;
            let richardson_error = abs(&sub(&value, &last_richardson, p));
            if mp::mpf_le(&richardson_error, &tol) {
                return Ok(Some(round(&value)));
            }
            last_richardson = value.clone();
            if mp::mpf_gt(&mp::mpf_mul(&eps(p), &maxc, p, RND), &tol) {
                try_richardson = false;
            }
            if mp::mpf_lt(&richardson_error, &error) {
                error = richardson_error;
                best = value;
            }
        }
        if try_shanks {
            shanks(&partial, &mut table, p);
            let row = table.last().expect("a row");
            let (est1, shanks_error) = if row.len() == 2 {
                (row[row.len() - 1].clone(), Mpf::zero())
            } else {
                maxc = abs(&row[row.len() - 2]);
                let (est1, est2) = (&row[row.len() - 1], &row[row.len() - 3]);
                (est1.clone(), abs(&sub(est1, est2, p)))
            };
            if mp::mpf_le(&shanks_error, &tol) {
                return Ok(Some(round(&est1)));
            }
            if mp::mpf_gt(&mp::mpf_mul(&eps(p), &maxc, p, RND), &tol) {
                try_shanks = false;
            }
            if mp::mpf_lt(&shanks_error, &error) {
                best = est1;
            }
        }
    }
    Ok(Some(round(&best)))
}

/// `richardson(seq)`: the extrapolated limit and the largest weight.
fn richardson(seq: &[Mpf], p: i64) -> (Mpf, Mpf) {
    let n = seq.len();
    let sign = |x: &Mpf| mp::mpf_sign(x);
    let even: Vec<Mpf>;
    let seq = if sign(&sub(&seq[n - 1], &seq[n - 2], p)) != sign(&sub(&seq[n - 2], &seq[n - 3], p))
    {
        even = seq.iter().step_by(2).cloned().collect();
        &even[..]
    } else {
        seq
    };
    let nn = (seq.len() / 2 - 1) as i64;
    let big = |k: i64| BigInt::from(k);
    let pow = |base: i64| {
        mp::mpf_pow_int(&mp::from_int(base, p, RND), &big(nn), p, RND)
            .unwrap_or_else(|_| Mpf::nan())
    };
    // c = (-1)**N * N**N / mpf(N!)
    let num = {
        let v = num_traits::pow::pow(big(nn), nn as usize);
        if nn % 2 == 1 { -v } else { v }
    };
    let fac: BigInt = (1..=nn).map(big).product();
    let mut c = div(&mp::from_int(num, 0, RND), &mp::from_int(fac, p, RND), p);
    let mut s = Mpf::zero();
    let mut maxc = Mpf::one();
    for k in 0..=nn {
        s = mp::mpf_add(
            &s,
            &mp::mpf_mul(&c, &seq[(nn + k) as usize], p, RND),
            p,
            RND,
        );
        let ac = abs(&c);
        if mp::mpf_gt(&ac, &maxc) {
            maxc = ac;
        }
        let up = mp::mpf_mul_int(&pow(k + nn + 1), &big(k - nn), p, RND);
        c = mp::mpf_mul(&c, &up, p, RND);
        let down = mp::mpf_mul_int(&pow(k + nn), &big(1 + k), p, RND);
        c = div(&c, &down, p);
    }
    (s, maxc)
}

/// `shanks(seq, table, randomized=True)`: the epsilon table extended in
/// place for the new terms of `seq`.
fn shanks(seq: &[Mpf], table: &mut Vec<Vec<Mpf>>, p: i64) {
    let start = table.len();
    let mut stop = seq.len() - 1;
    if stop & 1 == 1 {
        stop -= 1;
    }
    let eps = eps(p);
    let mut rnd = PyRandom::new(&BigInt::from(start));
    let one = Mpf::one();
    for i in start..stop {
        let mut row: Vec<Mpf> = Vec::with_capacity(i + 1);
        for j in 0..=i {
            let (a, mut b) = if j == 0 {
                (Mpf::zero(), sub(&seq[i + 1], &seq[i], p))
            } else {
                let a = if j == 1 {
                    seq[i].clone()
                } else {
                    table[i - 1][j - 2].clone()
                };
                (a, sub(&row[j - 1], &table[i - 1][j - 1], p))
            };
            if b.is_zero() {
                let bits = rnd.getrandbits(10) + 1;
                b = mp::mpf_mul_int(&eps, &bits, p, RND);
            }
            row.push(mp::mpf_add(&a, &div(&one, &b, p), p, RND));
        }
        table.push(row);
    }
}
