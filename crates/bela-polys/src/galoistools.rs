//! Dense univariate polynomials over `GF(p)`, from
//! `sympy/polys/galoistools.py`.
//!
//! Coefficients are `u64`s in `[0, p)` (products go through `u128`), so
//! `p < 2**63`, which covers SymPy's own uses (small primes for Zassenhaus
//! and Berlekamp; Hensel lifting runs over `ZZ`). The randomized steps use
//! a local generator: SymPy's `rng` is unseeded too, and every factor list
//! is sorted, so results don't depend on the random choices.
//!
//! `csolve_prime` and `gf_csolve` wait for `sympy.ntheory`.

use std::cell::Cell;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

use crate::densearith::charge_short;
use crate::domain::{Coef, PResult, PolyError, int_gcdex, within_work};

/// A polynomial over `GF(p)`, highest degree first, without leading zeros.
pub type Gf = Vec<u64>;

fn mulm(a: u64, b: u64, p: u64) -> u64 {
    // Factors below 2**32 multiply in 64 bits (a 128-bit remainder is a
    // library call).
    if (a | b) >> 32 == 0 {
        return (a * b) % p;
    }
    ((a as u128 * b as u128) % p as u128) as u64
}

fn addm(a: u64, b: u64, p: u64) -> u64 {
    match a.checked_add(b) {
        Some(s) => s % p,
        None => ((a as u128 + b as u128) % p as u128) as u64,
    }
}

fn subm(a: u64, b: u64, p: u64) -> u64 {
    if a >= b { (a - b) % p } else { p - (b - a) % p }
}

fn negm(a: u64, p: u64) -> u64 {
    if a == 0 { 0 } else { p - a % p }
}

/// `ZZ.invert(a, p)`: the inverse of `a` modulo `p`.
pub fn invert(a: u64, p: u64) -> PResult<u64> {
    // Extended Euclid on machine integers: the inverse modulo p, when it
    // exists, is unique, so this agrees with `int_gcdex`. |s| <= p < 2**64.
    // The remainders are nonnegative u64 values throughout. Keep division
    // there instead of using software i128 division; only the signed Bezout
    // coefficients need the wider representation.
    let (mut r0, mut r1) = (a, p);
    let (mut s0, mut s1) = (1i128, 0i128);
    while r1 != 0 {
        let q = r0 / r1;
        (r0, r1) = (r1, r0 % r1);
        (s0, s1) = (s1, s0 - q as i128 * s1);
    }
    if r0 != 1 {
        return Err(PolyError::NotInvertible);
    }
    Ok(s0.rem_euclid(p as i128) as u64)
}

// -- Chinese remaindering -----------------------------------------------------------

/// `gf_crt(U, M, K)`: the `v` with `v = U[i] (mod M[i])`.
pub fn gf_crt(us: &[BigInt], ms: &[BigInt]) -> BigInt {
    let p: BigInt = ms.iter().product();
    let mut v = BigInt::zero();
    for (u, m) in us.iter().zip(ms) {
        let e = p.div_floor(m);
        let (s, _, _) = int_gcdex(&e, m);
        v += &e * (u * s).mod_floor(m);
    }
    v.mod_floor(&p)
}

/// `gf_crt1(M, K)`: the parts of `gf_crt` that depend only on the moduli.
pub fn gf_crt1(ms: &[BigInt]) -> (BigInt, Vec<BigInt>, Vec<BigInt>) {
    let p: BigInt = ms.iter().product();
    let (mut es, mut ss) = (vec![], vec![]);
    for m in ms {
        let e = p.div_floor(m);
        ss.push(int_gcdex(&e, m).0.mod_floor(m));
        es.push(e);
    }
    (p, es, ss)
}

/// `gf_crt2(U, M, p, E, S, K)`.
pub fn gf_crt2(us: &[BigInt], ms: &[BigInt], p: &BigInt, es: &[BigInt], ss: &[BigInt]) -> BigInt {
    let mut v = BigInt::zero();
    for (((u, m), e), s) in us.iter().zip(ms).zip(es).zip(ss) {
        v += e * (u * s).mod_floor(m);
    }
    v.mod_floor(p)
}

/// `gf_int(a, p)`: the symmetric representative.
pub fn gf_int(a: u64, p: u64) -> i64 {
    if a <= p / 2 {
        a as i64
    } else {
        a as i64 - p as i64
    }
}

/// `gf_int` for an integer of any size.
pub fn gf_int_big(a: &BigInt, p: &BigInt) -> BigInt {
    if *a <= p.div_floor(&BigInt::from(2)) {
        a.clone()
    } else {
        a - p
    }
}

// -- basic tools ----------------------------------------------------------------

/// `gf_degree(f)` (`-1` for zero).
pub fn gf_degree(f: &[u64]) -> i64 {
    f.len() as i64 - 1
}

/// `gf_LC(f, K)` and `gf_TC(f, K)`.
pub fn gf_lc(f: &[u64]) -> u64 {
    f.first().copied().unwrap_or(0)
}

pub fn gf_tc(f: &[u64]) -> u64 {
    f.last().copied().unwrap_or(0)
}

/// `gf_strip(f)`.
pub fn gf_strip(mut f: Gf) -> Gf {
    let k = f.iter().take_while(|&&c| c == 0).count();
    f.drain(..k);
    f
}

/// `gf_trunc(f, p)`.
pub fn gf_trunc(f: &[u64], p: u64) -> Gf {
    gf_strip(f.iter().map(|&a| a % p).collect())
}

/// `gf_from_int_poly(f, p)` (and `gf_normal`): reduce integers mod `p`.
pub fn gf_from_int_poly(f: &[Coef], p: u64) -> Gf {
    let pb = BigInt::from(p);
    gf_strip(
        f.iter()
            .map(|c| c.as_int().mod_floor(&pb).try_into().unwrap())
            .collect(),
    )
}

/// `gf_to_int_poly(f, p, symmetric)`.
pub fn gf_to_int_poly(f: &[u64], p: u64, symmetric: bool) -> Vec<Coef> {
    f.iter()
        .map(|&c| {
            Coef::Int(if symmetric {
                gf_int(c, p).into()
            } else {
                c.into()
            })
        })
        .collect()
}

/// `gf_from_dict(f, p, K)` from `(degree, integer)` terms.
pub fn gf_from_dict(f: &[(usize, BigInt)], p: u64) -> Gf {
    let Some(n) = f.iter().map(|(k, _)| *k).max() else {
        return vec![];
    };
    let pb = BigInt::from(p);
    let mut h = vec![0u64; n + 1];
    for (k, c) in f {
        h[n - k] = c.mod_floor(&pb).try_into().unwrap();
    }
    gf_strip(h)
}

/// `gf_to_dict(f, p, symmetric)`: the nonzero terms by ascending degree.
pub fn gf_to_dict(f: &[u64], p: u64, symmetric: bool) -> Vec<(usize, i64)> {
    let n = f.len();
    (0..n)
        .filter_map(|k| {
            let c = f[n - 1 - k];
            let a = if symmetric { gf_int(c, p) } else { c as i64 };
            (a != 0).then_some((k, a))
        })
        .collect()
}

// -- arithmetic ---------------------------------------------------------------------

/// `gf_neg(f, p, K)`.
pub fn gf_neg(f: &[u64], p: u64) -> Gf {
    f.iter().map(|&c| negm(c, p)).collect()
}

/// `gf_add_ground(f, a, p, K)`.
pub fn gf_add_ground(f: &[u64], a: u64, p: u64) -> Gf {
    let a = match f.last() {
        None => a % p,
        Some(&t) => {
            let a = addm(t, a, p);
            if f.len() > 1 {
                let mut h = f[..f.len() - 1].to_vec();
                h.push(a);
                return h;
            }
            a
        }
    };
    if a == 0 { vec![] } else { vec![a] }
}

/// `gf_sub_ground(f, a, p, K)`.
pub fn gf_sub_ground(f: &[u64], a: u64, p: u64) -> Gf {
    let a = match f.last() {
        None => negm(a % p, p),
        Some(&t) => {
            let a = subm(t, a, p);
            if f.len() > 1 {
                let mut h = f[..f.len() - 1].to_vec();
                h.push(a);
                return h;
            }
            a
        }
    };
    if a == 0 { vec![] } else { vec![a] }
}

/// `gf_mul_ground(f, a, p, K)`.
pub fn gf_mul_ground(f: &[u64], a: u64, p: u64) -> Gf {
    if a == 0 {
        return vec![];
    }
    f.iter().map(|&b| mulm(a, b, p)).collect()
}

/// `gf_quo_ground(f, a, p, K)`.
pub fn gf_quo_ground(f: &[u64], a: u64, p: u64) -> PResult<Gf> {
    Ok(gf_mul_ground(f, invert(a, p)?, p))
}

/// `gf_add(f, g, p, K)`.
pub fn gf_add(f: &[u64], g: &[u64], p: u64) -> Gf {
    if f.is_empty() {
        return g.to_vec();
    }
    if g.is_empty() {
        return f.to_vec();
    }
    charge_short(f.len().max(g.len()), 1);
    if f.len() == g.len() {
        return gf_strip(f.iter().zip(g).map(|(&a, &b)| addm(a, b, p)).collect());
    }
    let (hi, lo) = if f.len() > g.len() { (f, g) } else { (g, f) };
    let k = hi.len() - lo.len();
    let mut h = hi[..k].to_vec();
    h.extend(hi[k..].iter().zip(lo).map(|(&a, &b)| addm(a, b, p)));
    h
}

/// `gf_sub(f, g, p, K)`.
pub fn gf_sub(f: &[u64], g: &[u64], p: u64) -> Gf {
    if g.is_empty() {
        return f.to_vec();
    }
    if f.is_empty() {
        return gf_neg(g, p);
    }
    charge_short(f.len().max(g.len()), 1);
    if f.len() == g.len() {
        return gf_strip(f.iter().zip(g).map(|(&a, &b)| subm(a, b, p)).collect());
    }
    if f.len() > g.len() {
        let k = f.len() - g.len();
        let mut h = f[..k].to_vec();
        h.extend(f[k..].iter().zip(g).map(|(&a, &b)| subm(a, b, p)));
        h
    } else {
        let k = g.len() - f.len();
        let mut h = gf_neg(&g[..k], p);
        h.extend(f.iter().zip(&g[k..]).map(|(&a, &b)| subm(a, b, p)));
        h
    }
}

/// `gf_mul(f, g, p, K)`.
pub fn gf_mul(f: &[u64], g: &[u64], p: u64) -> Gf {
    if f.is_empty() || g.is_empty() {
        return vec![];
    }
    charge_short(f.len(), g.len());
    let (df, dg) = (f.len() - 1, g.len() - 1);
    let mut h = Vec::with_capacity(df + dg + 1);
    // Products of coefficients below 2**32 are below 2**64, so up to 2**64
    // of them sum in a u128 without reducing each step.
    let small = f.iter().chain(g).all(|&c| c >> 32 == 0);
    for i in 0..=df + dg {
        let mut coeff = 0u128;
        let terms = i.saturating_sub(dg)..=i.min(df);
        if small {
            for j in terms {
                coeff += (f[j] * g[i - j]) as u128;
            }
            coeff %= p as u128;
        } else {
            for j in terms {
                coeff = (coeff + f[j] as u128 * g[i - j] as u128) % p as u128;
            }
        }
        h.push(coeff as u64);
    }
    gf_strip(h)
}

/// `gf_sqr(f, p, K)`.
pub fn gf_sqr(f: &[u64], p: u64) -> Gf {
    gf_mul(f, f, p)
}

/// `gf_add_mul` and `gf_sub_mul`.
pub fn gf_add_mul(f: &[u64], g: &[u64], h: &[u64], p: u64) -> Gf {
    gf_add(f, &gf_mul(g, h, p), p)
}

pub fn gf_sub_mul(f: &[u64], g: &[u64], h: &[u64], p: u64) -> Gf {
    gf_sub(f, &gf_mul(g, h, p), p)
}

/// `gf_expand(F, p, K)` for `(lc, [(f, k)])`.
pub fn gf_expand(lc: u64, fs: &[(Gf, usize)], p: u64) -> Gf {
    let mut g = vec![lc];
    for (f, k) in fs {
        g = gf_mul(&g, &gf_pow(f, *k, p), p);
    }
    g
}

/// `gf_div(f, g, p, K)`.
pub fn gf_div(f: &[u64], g: &[u64], p: u64) -> PResult<(Gf, Gf)> {
    if g.is_empty() {
        return Err(PolyError::ZeroDivision);
    }
    let (df, dg) = (gf_degree(f), gf_degree(g));
    if df < dg {
        return Ok((vec![], f.to_vec()));
    }
    let inv = invert(g[0], p)?;
    let (df, dg) = (df as usize, dg as usize);
    let mut h = f.to_vec();
    let dq = df - dg;
    charge_short(dq + 1, g.len());
    if p >> 32 == 0 && f.iter().chain(g).all(|&c| c >> 32 == 0) {
        // Every coefficient and every computed entry is below 2**32, so
        // each product is below 2**64 and a row of them sums in a u128
        // with one reduction (as in `gf_mul`).
        let p128 = p as u128;
        for i in 0..=df {
            let lo = dg.saturating_sub(i);
            let hi = (df - i).min(dg.wrapping_sub(1));
            let mut sum = 0u128;
            if dg >= 1 && lo <= hi {
                for j in lo..=hi {
                    sum += (h[i + j - dg] * g[dg - j]) as u128;
                }
            }
            let s = (sum % p128) as u64;
            let c = h[i] % p;
            let mut coeff = if c >= s { c - s } else { c + p - s };
            if i <= dq {
                coeff = mulm(coeff, inv, p);
            }
            h[i] = coeff;
        }
        let r = gf_strip(h[dq + 1..].to_vec());
        h.truncate(dq + 1);
        return Ok((h, r));
    }
    for i in 0..=df {
        let mut coeff = h[i];
        // j runs over max(0, dg - i) ..= min(df - i, dg - 1)
        let lo = dg.saturating_sub(i);
        let hi = (df - i).min(dg.wrapping_sub(1));
        if dg >= 1 && lo <= hi {
            for j in lo..=hi {
                coeff = subm(coeff, mulm(h[i + j - dg], g[dg - j], p), p);
            }
        }
        if i <= dq {
            coeff = mulm(coeff, inv, p);
        }
        h[i] = coeff;
    }
    let r = gf_strip(h[dq + 1..].to_vec());
    h.truncate(dq + 1);
    Ok((h, r))
}

/// `gf_rem`, `gf_quo` and `gf_exquo`.
pub fn gf_rem(f: &[u64], g: &[u64], p: u64) -> PResult<Gf> {
    Ok(gf_div(f, g, p)?.1)
}

pub fn gf_quo(f: &[u64], g: &[u64], p: u64) -> PResult<Gf> {
    Ok(gf_div(f, g, p)?.0)
}

pub fn gf_exquo(f: &[u64], g: &[u64], p: u64) -> PResult<Gf> {
    let (q, r) = gf_div(f, g, p)?;
    if r.is_empty() {
        Ok(q)
    } else {
        Err(PolyError::ExactQuotientFailed)
    }
}

/// `gf_lshift(f, n, K)` and `gf_rshift(f, n, K)`.
pub fn gf_lshift(f: &[u64], n: usize) -> Gf {
    if f.is_empty() {
        return vec![];
    }
    let mut h = f.to_vec();
    h.extend(std::iter::repeat_n(0, n));
    h
}

pub fn gf_rshift(f: &[u64], n: usize) -> (Gf, Gf) {
    if n == 0 {
        return (f.to_vec(), vec![]);
    }
    let k = f.len().saturating_sub(n);
    (f[..k].to_vec(), f[k..].to_vec())
}

/// `gf_pow(f, n, p, K)`.
pub fn gf_pow(f: &[u64], n: usize, p: u64) -> Gf {
    match n {
        0 => return vec![1],
        1 => return f.to_vec(),
        2 => return gf_sqr(f, p),
        _ => {}
    }
    let (mut f, mut n, mut h) = (f.to_vec(), n, vec![1]);
    loop {
        if n & 1 == 1 {
            h = gf_mul(&h, &f, p);
            n -= 1;
        }
        n >>= 1;
        if n == 0 {
            return h;
        }
        f = gf_sqr(&f, p);
    }
}

/// `gf_pow_mod(f, n, g, p, K)`: `f**n mod g`.
pub fn gf_pow_mod(f: &[u64], n: u64, g: &[u64], p: u64) -> PResult<Gf> {
    match n {
        0 => return Ok(vec![1]),
        1 => return gf_rem(f, g, p),
        2 => return gf_rem(&gf_sqr(f, p), g, p),
        _ => {}
    }
    let (mut f, mut n, mut h) = (f.to_vec(), n, vec![1]);
    loop {
        if n & 1 == 1 {
            h = gf_rem(&gf_mul(&h, &f, p), g, p)?;
            n -= 1;
        }
        n >>= 1;
        if n == 0 {
            return Ok(h);
        }
        f = gf_rem(&gf_sqr(&f, p), g, p)?;
    }
}

/// [`gf_pow_mod`] for an exponent of any size, not negative.
pub fn gf_pow_mod_big(f: &[u64], n: &BigInt, g: &[u64], p: u64) -> PResult<Gf> {
    if let Some(n) = n.to_u64() {
        return gf_pow_mod(f, n, g, p);
    }
    let mut h = vec![1];
    for i in (0..n.bits()).rev() {
        h = gf_rem(&gf_sqr(&h, p), g, p)?;
        if n.bit(i) {
            h = gf_rem(&gf_mul(&h, f, p), g, p)?;
        }
    }
    Ok(h)
}

/// `gf_frobenius_monomial_base(g, p, K)`: `x**(i*p) mod g` for `i < deg g`.
pub fn gf_frobenius_monomial_base(g: &[u64], p: u64) -> PResult<Vec<Gf>> {
    let n = gf_degree(g);
    if n <= 0 {
        return Ok(vec![]);
    }
    let n = n as usize;
    let mut b = vec![vec![]; n];
    b[0] = vec![1];
    if p < n as u64 {
        for i in 1..n {
            let mon = gf_lshift(&b[i - 1], p as usize);
            b[i] = gf_rem(&mon, g, p)?;
        }
    } else if n > 1 {
        b[1] = gf_pow_mod(&[1, 0], p, g, p)?;
        for i in 2..n {
            b[i] = gf_rem(&gf_mul(&b[i - 1], &b[1], p), g, p)?;
        }
    }
    Ok(b)
}

/// `gf_frobenius_map(f, g, b, p, K)`: `f**p mod g` from the monomial base.
pub fn gf_frobenius_map(f: &[u64], g: &[u64], b: &[Gf], p: u64) -> PResult<Gf> {
    let m = gf_degree(g);
    let f = if gf_degree(f) >= m {
        gf_rem(f, g, p)?
    } else {
        f.to_vec()
    };
    if f.is_empty() {
        return Ok(vec![]);
    }
    let n = f.len() - 1;
    let mut sf = vec![f[n]];
    for i in 1..=n {
        let v = gf_mul_ground(&b[i], f[n - i], p);
        sf = gf_add(&sf, &v, p);
    }
    Ok(sf)
}

/// Monomial Frobenius basis for repeated applications at a factoring prime.
/// For small primes a whole matrix-vector product fits in u32 accumulators;
/// reducing once per output coefficient and storing contiguous rows avoids
/// modular division, temporary polynomials and stripping per basis vector.
enum FactorFrobenius {
    Dense {
        width: usize,
        rows: Vec<u32>,
        p: u32,
        reciprocal: u64,
        inverses: Vec<u32>,
    },
    Ordinary(Vec<Gf>),
}

impl FactorFrobenius {
    fn new(g: &[u64], p: u64) -> PResult<Self> {
        let base = gf_frobenius_monomial_base(g, p)?;
        let width = base.len();
        // Limit dense scratch to 4 MiB. Even at the widest row each
        // accumulator is at most 1024 * 254^2, safely below u32::MAX.
        if (2..256).contains(&p) && (24..=1024).contains(&width) && crate::primes::isprime_u64(p) {
            let mut rows = vec![0; width * width];
            for (dst, src) in rows.chunks_exact_mut(width).zip(base) {
                let offset = width - src.len();
                for (out, a) in dst[offset..].iter_mut().zip(src) {
                    *out = (a % p) as u32;
                }
            }
            let mut inverses = vec![0u32; p as usize];
            inverses[1] = 1;
            for a in 2..p {
                inverses[a as usize] =
                    (p - ((p / a) * u64::from(inverses[(p % a) as usize])) % p) as u32;
            }
            Ok(Self::Dense {
                width,
                rows,
                p: p as u32,
                reciprocal: (1u64 << 32) / p,
                inverses,
            })
        } else {
            Ok(Self::Ordinary(base))
        }
    }

    fn apply(&self, f: &[u64], g: &[u64], p: u64) -> PResult<Gf> {
        let (width, rows) = match self {
            Self::Dense { width, rows, .. } => (*width, rows),
            Self::Ordinary(base) => return gf_frobenius_map(f, g, base, p),
        };
        if f.len() > width {
            return self.apply(&gf_rem(f, g, p)?, g, p);
        }
        if f.is_empty() {
            return Ok(vec![]);
        }
        let mut sums = vec![0u32; width];
        for (row, &c) in rows.chunks_exact(width).zip(f.iter().rev()) {
            let c = (c % p) as u32;
            if c != 0 {
                for (sum, &a) in sums.iter_mut().zip(row) {
                    *sum += a * c;
                }
            }
        }
        Ok(gf_strip(
            sums.into_iter().map(|s| (s % p as u32) as u64).collect(),
        ))
    }

    fn gcd(&self, f: &[u64], g: &[u64], p64: u64) -> PResult<Gf> {
        let Self::Dense {
            p,
            reciprocal,
            inverses,
            ..
        } = self
        else {
            return gf_gcd(f, g, p64);
        };
        let (p, reciprocal) = (*p, *reciprocal);
        // For n < 2^32, the quotient computed with floor(2^32/p) is
        // exact or one too small. One correction gives the reduced word.
        let rem = |n: u32| {
            let q = ((u64::from(n) * reciprocal) >> 32) as u32;
            let r = n - q * p;
            if r >= p { r - p } else { r }
        };
        let words = |f: &[u64]| f.iter().map(|&x| (x % p64) as u32).collect::<Vec<_>>();
        let (mut a, mut b) = (words(f), words(g));
        let strip = |v: &[u32]| v.iter().position(|&c| c != 0).unwrap_or(v.len());
        let (mut i, mut j) = (strip(&a), strip(&b));
        while j < b.len() {
            let d = &b[j..];
            if d.len() == 1 {
                return Ok(vec![1]);
            }
            let inv = inverses[d[0] as usize];
            while a.len() - i >= d.len() {
                let c = p - rem(a[i] * inv);
                if c != p {
                    for (x, &y) in a[i + 1..][..d.len() - 1].iter_mut().zip(&d[1..]) {
                        *x = rem(*x + c * y);
                    }
                }
                i += 1;
            }
            i += strip(&a[i..]);
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut i, &mut j);
        }
        if i == a.len() {
            return Ok(vec![]);
        }
        let inv = inverses[a[i] as usize];
        Ok(a[i..].iter().map(|x| u64::from(rem(x * inv))).collect())
    }
}

fn gf_pow_pnm1d2(f: &[u64], n: usize, g: &[u64], b: &FactorFrobenius, p: u64) -> PResult<Gf> {
    let f = gf_rem(f, g, p)?;
    let (mut h, mut r) = (f.clone(), f);
    for _ in 1..n {
        h = b.apply(&h, g, p)?;
        r = gf_rem(&gf_mul(&r, &h, p), g, p)?;
    }
    gf_pow_mod(&r, (p - 1) / 2, g, p)
}

/// `gf_gcd(f, g, p, K)`: the monic gcd.
pub fn gf_gcd(f: &[u64], g: &[u64], p: u64) -> PResult<Gf> {
    let (mut f, mut g) = (f.to_vec(), g.to_vec());
    while !g.is_empty() {
        let r = gf_rem(&f, &g, p)?;
        f = std::mem::replace(&mut g, r);
    }
    Ok(gf_monic(&f, p)?.1)
}

/// `gf_lcm(f, g, p, K)`.
pub fn gf_lcm(f: &[u64], g: &[u64], p: u64) -> PResult<Gf> {
    if f.is_empty() || g.is_empty() {
        return Ok(vec![]);
    }
    let h = gf_quo(&gf_mul(f, g, p), &gf_gcd(f, g, p)?, p)?;
    Ok(gf_monic(&h, p)?.1)
}

/// `gf_cofactors(f, g, p, K)`.
pub fn gf_cofactors(f: &[u64], g: &[u64], p: u64) -> PResult<(Gf, Gf, Gf)> {
    if f.is_empty() && g.is_empty() {
        return Ok((vec![], vec![], vec![]));
    }
    let h = gf_gcd(f, g, p)?;
    let (a, b) = (gf_quo(f, &h, p)?, gf_quo(g, &h, p)?);
    Ok((h, a, b))
}

/// `gf_gcdex(f, g, p, K)`: `(s, t, h)` with `s*f + t*g = h`, `h` monic.
pub fn gf_gcdex(f: &[u64], g: &[u64], p: u64) -> PResult<(Gf, Gf, Gf)> {
    if f.is_empty() && g.is_empty() {
        return Ok((vec![1], vec![], vec![]));
    }
    let (p0, mut r0) = gf_monic(f, p)?;
    let (p1, mut r1) = gf_monic(g, p)?;
    if f.is_empty() {
        return Ok((vec![], vec![invert(p1, p)?], r1));
    }
    if g.is_empty() {
        return Ok((vec![invert(p0, p)?], vec![], r0));
    }
    let (mut s0, mut s1) = (vec![invert(p0, p)?], vec![]);
    let (mut t0, mut t1) = (vec![], vec![invert(p1, p)?]);
    loop {
        let (q, r) = gf_div(&r0, &r1, p)?;
        if r.is_empty() {
            break;
        }
        let (lc, nr1) = gf_monic(&r, p)?;
        r0 = std::mem::replace(&mut r1, nr1);
        let inv = invert(lc, p)?;
        let s = gf_sub_mul(&s0, &s1, &q, p);
        let t = gf_sub_mul(&t0, &t1, &q, p);
        s0 = std::mem::replace(&mut s1, gf_mul_ground(&s, inv, p));
        t0 = std::mem::replace(&mut t1, gf_mul_ground(&t, inv, p));
    }
    Ok((s1, t1, r1))
}

/// `gf_monic(f, p, K)`: `(lc, f/lc)`.
pub fn gf_monic(f: &[u64], p: u64) -> PResult<(u64, Gf)> {
    match f.first() {
        None => Ok((0, vec![])),
        Some(&1) => Ok((1, f.to_vec())),
        Some(&lc) => Ok((lc, gf_quo_ground(f, lc, p)?)),
    }
}

/// `gf_diff(f, p, K)`.
pub fn gf_diff(f: &[u64], p: u64) -> Gf {
    let df = gf_degree(f);
    if df <= 0 {
        return vec![];
    }
    let df = df as usize;
    let mut h = vec![0; df];
    let mut n = df;
    for &coeff in &f[..df] {
        h[df - n] = mulm(coeff, (n as u64) % p, p);
        n -= 1;
    }
    gf_strip(h)
}

/// `gf_eval(f, a, p, K)` and `gf_multi_eval(f, A, p, K)`.
pub fn gf_eval(f: &[u64], a: u64, p: u64) -> u64 {
    f.iter().fold(0, |r, &c| addm(mulm(r, a, p), c, p))
}

pub fn gf_multi_eval(f: &[u64], a: &[u64], p: u64) -> Vec<u64> {
    a.iter().map(|&x| gf_eval(f, x, p)).collect()
}

/// `gf_compose(f, g, p, K)`: `f(g)`.
pub fn gf_compose(f: &[u64], g: &[u64], p: u64) -> Gf {
    if g.len() <= 1 {
        return gf_strip(vec![gf_eval(f, gf_lc(g), p)]);
    }
    if f.is_empty() {
        return vec![];
    }
    let mut h = vec![f[0]];
    for &c in &f[1..] {
        h = gf_add_ground(&gf_mul(&h, g, p), c, p);
    }
    h
}

/// `gf_compose_mod(g, h, f, p, K)`: `g(h) mod f`.
pub fn gf_compose_mod(g: &[u64], h: &[u64], f: &[u64], p: u64) -> PResult<Gf> {
    if g.is_empty() {
        return Ok(vec![]);
    }
    let mut comp = vec![g[0]];
    for &a in &g[1..] {
        comp = gf_add_ground(&gf_mul(&comp, h, p), a, p);
        comp = gf_rem(&comp, f, p)?;
    }
    Ok(comp)
}

/// `gf_trace_map(a, b, c, n, f, p, K)`.
pub fn gf_trace_map(
    a: &[u64],
    b: &[u64],
    c: &[u64],
    n: usize,
    f: &[u64],
    p: u64,
) -> PResult<(Gf, Gf)> {
    let mut u = gf_compose_mod(a, b, f, p)?;
    let mut v = b.to_vec();
    let (mut uu, mut vv) = if n & 1 == 1 {
        (gf_add(a, &u, p), b.to_vec())
    } else {
        (a.to_vec(), c.to_vec())
    };
    let mut n = n >> 1;
    while n != 0 {
        u = gf_add(&u, &gf_compose_mod(&u, &v, f, p)?, p);
        v = gf_compose_mod(&v, &v, f, p)?;
        if n & 1 == 1 {
            uu = gf_add(&uu, &gf_compose_mod(&u, &vv, f, p)?, p);
            vv = gf_compose_mod(&v, &vv, f, p)?;
        }
        n >>= 1;
    }
    Ok((gf_compose_mod(a, &vv, f, p)?, uu))
}

fn gf_trace_map_frob(f: &[u64], n: usize, g: &[u64], b: &[Gf], p: u64) -> PResult<Gf> {
    let f = gf_rem(f, g, p)?;
    let (mut h, mut r) = (f.clone(), f);
    for _ in 1..n {
        h = gf_frobenius_map(&h, g, b, p)?;
        r = gf_rem(&gf_add(&r, &h, p), g, p)?;
    }
    Ok(r)
}

// -- randomness ---------------------------------------------------------------------

thread_local! {
    static RNG: Cell<u64> = const { Cell::new(0x853c_49e6_748f_ea9b) };
}

/// A uniform integer in `[0, n)` (SplitMix64).
fn rand_below(n: u64) -> u64 {
    RNG.with(|s| {
        let mut z = s.get().wrapping_add(0x9e37_79b9_7f4a_7c15);
        s.set(z);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        ((z as u128 * n as u128) >> 64) as u64
    })
}

/// `gf_random(n, p, K)`: a random monic polynomial of degree `n`.
pub fn gf_random(n: usize, p: u64) -> Gf {
    let mut f = vec![1];
    f.extend((0..n).map(|_| rand_below(p)));
    f
}

/// `gf_irreducible(n, p, K)`: a random monic irreducible polynomial.
pub fn gf_irreducible(n: usize, p: u64) -> PResult<Gf> {
    loop {
        let f = gf_random(n, p);
        if gf_irreducible_p(&f, p)? {
            return Ok(f);
        }
    }
}

// -- irreducibility and square-freeness -------------------------------------------------

/// `gf_irred_p_ben_or(f, p, K)`.
pub fn gf_irred_p_ben_or(f: &[u64], p: u64) -> PResult<bool> {
    let n = gf_degree(f);
    if n <= 1 {
        return Ok(true);
    }
    let (_, f) = gf_monic(f, p)?;
    let x = [1, 0];
    if n < 5 {
        let hh = gf_pow_mod(&x, p, &f, p)?;
        let mut h = hh.clone();
        for _ in 0..n / 2 {
            let g = gf_sub(&h, &x, p);
            if gf_gcd(&f, &g, p)? != [1] {
                return Ok(false);
            }
            h = gf_compose_mod(&h, &hh, &f, p)?;
        }
    } else {
        let b = gf_frobenius_monomial_base(&f, p)?;
        let mut h = gf_frobenius_map(&x, &f, &b, p)?;
        for _ in 0..n / 2 {
            let g = gf_sub(&h, &x, p);
            if gf_gcd(&f, &g, p)? != [1] {
                return Ok(false);
            }
            h = gf_frobenius_map(&h, &f, &b, p)?;
        }
    }
    Ok(true)
}

/// The distinct prime factors of `n`.
fn prime_factors(mut n: usize) -> Vec<usize> {
    let mut ps = vec![];
    let mut d = 2;
    while d * d <= n {
        if n % d == 0 {
            ps.push(d);
            while n % d == 0 {
                n /= d;
            }
        }
        d += 1;
    }
    if n > 1 {
        ps.push(n);
    }
    ps
}

/// `gf_irred_p_rabin(f, p, K)`.
pub fn gf_irred_p_rabin(f: &[u64], p: u64) -> PResult<bool> {
    let n = gf_degree(f);
    if n <= 1 {
        return Ok(true);
    }
    let n = n as usize;
    let (_, f) = gf_monic(f, p)?;
    let x = vec![1, 0];
    let indices: Vec<usize> = prime_factors(n).into_iter().map(|d| n / d).collect();
    let b = gf_frobenius_monomial_base(&f, p)?;
    let mut h = b[1].clone();
    for i in 1..n {
        if indices.contains(&i) {
            let g = gf_sub(&h, &x, p);
            if gf_gcd(&f, &g, p)? != [1] {
                return Ok(false);
            }
        }
        h = gf_frobenius_map(&h, &f, &b, p)?;
    }
    Ok(h == x)
}

/// `gf_irreducible_p(f, p, K)`, by the `GF_IRRED_METHOD` (Rabin's test
/// by default; an unknown method is SymPy's `KeyError`).
pub fn gf_irreducible_p(f: &[u64], p: u64) -> PResult<bool> {
    match crate::polyconfig::string("GF_IRRED_METHOD").as_str() {
        "ben-or" => gf_irred_p_ben_or(f, p),
        "rabin" => gf_irred_p_rabin(f, p),
        m => Err(PolyError::Other(format!("KeyError: {m}"))),
    }
}

/// `gf_sqf_p(f, p, K)`.
pub fn gf_sqf_p(f: &[u64], p: u64) -> PResult<bool> {
    let (_, f) = gf_monic(f, p)?;
    if f.is_empty() {
        return Ok(true);
    }
    Ok(gf_gcd(&f, &gf_diff(&f, p), p)? == [1])
}

/// `gf_sqf_part(f, p, K)`.
pub fn gf_sqf_part(f: &[u64], p: u64) -> PResult<Gf> {
    let (_, sqf) = gf_sqf_list(f, p)?;
    let mut g = vec![1];
    for (f, _) in sqf {
        g = gf_mul(&g, &f, p);
    }
    Ok(g)
}

/// `gf_sqf_list(f, p, K)`: `(lc, [(factor, multiplicity)])`.
pub fn gf_sqf_list(f: &[u64], p: u64) -> PResult<(u64, Vec<(Gf, usize)>)> {
    let (mut n, mut sqf, mut factors, r) = (1usize, false, vec![], p as usize);
    let (lc, mut f) = gf_monic(f, p)?;
    if gf_degree(&f) < 1 {
        return Ok((lc, vec![]));
    }
    loop {
        let ff = gf_diff(&f, p);
        if !ff.is_empty() {
            let mut g = gf_gcd(&f, &ff, p)?;
            let mut h = gf_quo(&f, &g, p)?;
            let mut i = 1;
            while h != [1] {
                let gg = gf_gcd(&g, &h, p)?;
                let hh = gf_quo(&h, &gg, p)?;
                if gf_degree(&hh) > 0 {
                    factors.push((hh, i * n));
                }
                g = gf_quo(&g, &gg, p)?;
                h = gg;
                i += 1;
            }
            if g == [1] {
                sqf = true;
            } else {
                f = g;
            }
        }
        if sqf {
            break;
        }
        // f is a p-th power: take the root.
        let d = gf_degree(&f) as usize / r;
        for i in 0..=d {
            f[i] = f[i * r];
        }
        f.truncate(d + 1);
        n *= r;
    }
    Ok((lc, factors))
}

// -- factorization ------------------------------------------------------------------

/// `_sort_factors(factors, multiple=False)`: by length, then coefficients.
pub fn sort_factors(fs: &mut [Gf]) {
    fs.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
}

/// `_sort_factors(factors)`: by length, multiplicity, then coefficients.
pub fn sort_factors_multiple(fs: &mut [(Gf, usize)]) {
    fs.sort_by(|(a, m), (b, n)| a.len().cmp(&b.len()).then(m.cmp(n)).then_with(|| a.cmp(b)));
}

/// `gf_Qmatrix(f, p, K)`: Berlekamp's matrix.
pub fn gf_qmatrix(f: &[u64], p: u64) -> Vec<Vec<u64>> {
    let (n, r) = (gf_degree(f) as usize, p as usize);
    let mut q = vec![0u64; n];
    q[0] = 1;
    let mut qm = vec![vec![]; n];
    qm[0] = q.clone();
    for i in 1..=(n - 1) * r {
        let c = q[n - 1];
        let mut qq = vec![negm(mulm(c, f[n], p), p)];
        for j in 1..n {
            qq.push(subm(q[j - 1], mulm(c, f[n - j], p), p));
        }
        if i % r == 0 {
            qm[i / r] = qq.clone();
        }
        q = qq;
    }
    qm
}

/// `gf_Qbasis(Q, p, K)`: a basis of the kernel of `Q - I`.
#[allow(clippy::needless_range_loop)] // index-for-index with SymPy's elimination
pub fn gf_qbasis(qm: &[Vec<u64>], p: u64) -> PResult<Vec<Vec<u64>>> {
    let mut q: Vec<Vec<u64>> = qm.to_vec();
    let n = q.len();
    for k in 0..n {
        q[k][k] = subm(q[k][k], 1, p);
    }
    for k in 0..n {
        let Some(i) = (k..n).find(|&i| q[k][i] != 0) else {
            continue;
        };
        let inv = invert(q[k][i], p)?;
        for row in q.iter_mut() {
            row[i] = mulm(row[i], inv, p);
        }
        for row in q.iter_mut() {
            row.swap(k, i);
        }
        for i in 0..n {
            if i != k {
                let c = q[k][i];
                for j in 0..n {
                    q[j][i] = subm(q[j][i], mulm(q[j][k], c, p), p);
                }
            }
        }
    }
    for (i, row) in q.iter_mut().enumerate() {
        for (j, x) in row.iter_mut().enumerate() {
            *x = if i == j { subm(1, *x, p) } else { negm(*x, p) };
        }
    }
    Ok(q.into_iter()
        .filter(|r| r.iter().any(|&x| x != 0))
        .collect())
}

/// `gf_berlekamp(f, p, K)`: factor a monic square-free `f` (small `p`).
pub fn gf_berlekamp(f: &[u64], p: u64) -> PResult<Vec<Gf>> {
    let qm = gf_qmatrix(f, p);
    let vs: Vec<Gf> = gf_qbasis(&qm, p)?
        .into_iter()
        .map(|v| gf_strip(v.into_iter().rev().collect()))
        .collect();
    let mut factors = vec![f.to_vec()];
    for v in vs.iter().skip(1) {
        for f0 in factors.clone() {
            let mut f = f0;
            let mut s = 0;
            while s < p {
                let g = gf_sub_ground(v, s, p);
                let h = gf_gcd(&f, &g, p)?;
                if h != [1] && h != f {
                    let pos = factors.iter().position(|x| *x == f).unwrap();
                    factors.remove(pos);
                    f = gf_quo(&f, &h, p)?;
                    factors.push(f.clone());
                    factors.push(h);
                }
                if factors.len() == vs.len() {
                    sort_factors(&mut factors);
                    return Ok(factors);
                }
                s += 1;
            }
        }
    }
    sort_factors(&mut factors);
    Ok(factors)
}

/// `gf_ddf_zassenhaus(f, p, K)`: distinct-degree factorization.
pub fn gf_ddf_zassenhaus(f: &[u64], p: u64) -> PResult<Vec<(Gf, usize)>> {
    Ok(gf_ddf_zassenhaus_bounded(f, p, usize::MAX)?.expect("unbounded"))
}

/// `gf_ddf_zassenhaus`, or `None` as soon as the factors found number at
/// least `limit` (counting `deg(h) / i` for each group).
///
/// SymPy reduces `x**(p**i)` modulo the remaining cofactor and recomputes
/// its Frobenius base after each group it splits off; reducing modulo the
/// original `f` gives the same residues modulo every cofactor (a divisor
/// of `f`), so the base is computed once.
pub fn gf_ddf_zassenhaus_bounded(
    f: &[u64],
    p: u64,
    limit: usize,
) -> PResult<Option<Vec<(Gf, usize)>>> {
    let (mut i, mut g, mut factors) = (1usize, vec![1, 0], vec![]);
    let f0 = f.to_vec();
    let mut f = f.to_vec();
    let b = FactorFrobenius::new(&f0, p)?;
    let mut count = 0usize;
    while 2 * i as i64 <= gf_degree(&f) {
        within_work()?;
        g = b.apply(&g, &f0, p)?;
        let h = b.gcd(&f, &gf_sub(&g, &[1, 0], p), p)?;
        if h != [1] {
            f = gf_quo(&f, &h, p)?;
            count += gf_degree(&h) as usize / i;
            factors.push((h, i));
            if count >= limit {
                return Ok(None);
            }
        }
        i += 1;
    }
    if f != [1] {
        let d = gf_degree(&f) as usize;
        factors.push((f, d));
        count += 1;
        if count >= limit {
            return Ok(None);
        }
    }
    Ok(Some(factors))
}

/// `gf_edf_zassenhaus(f, n, p, K)`: equal-degree factorization
/// (Cantor-Zassenhaus).
pub fn gf_edf_zassenhaus(f: &[u64], n: usize, p: u64) -> PResult<Vec<Gf>> {
    let degree = gf_degree(f);
    if degree <= 0 || degree as usize <= n {
        return Ok(vec![f.to_vec()]);
    }
    if n == 0 {
        return Err(PolyError::ZeroDivision);
    }
    if degree as usize % n != 0 {
        return Err(invalid_equal_degree());
    }
    let b = (p != 2).then(|| FactorFrobenius::new(f, p)).transpose()?;
    let mut t = vec![1, 0];
    // In characteristic two the trace of an even power equals the trace
    // of its half-power on every degree-n component. A valid square-free
    // input with several components therefore splits on some odd monomial
    // of degree below deg(f): those traces and the constant trace span all
    // trace vectors. Odd characteristic uses bounded random trials.
    let attempts = if p == 2 { degree as usize / 2 } else { 128 };
    for _ in 0..attempts {
        within_work()?;
        let g = if p == 2 {
            let (mut h, mut r) = (t.clone(), t.clone());
            for _ in 0..n - 1 {
                r = gf_pow_mod(&r, 2, f, p)?;
                h = gf_add(&h, &r, p);
            }
            let g = gf_gcd(f, &h, p)?;
            t.extend([0, 0]);
            t = gf_rem(&t, f, p)?;
            g
        } else {
            let r = gf_random(2 * n - 1, p);
            let h = gf_pow_pnm1d2(&r, n, f, b.as_ref().expect("odd characteristic"), p)?;
            gf_gcd(f, &gf_sub_ground(&h, 1, p), p)?
        };
        let split_degree = gf_degree(&g);
        if split_degree > 0 && split_degree < degree {
            if split_degree as usize % n != 0 {
                return Err(invalid_equal_degree());
            }
            let mut factors = gf_edf_zassenhaus(&g, n, p)?;
            factors.extend(gf_edf_zassenhaus(&gf_quo(f, &g, p)?, n, p)?);
            sort_factors(&mut factors);
            return Ok(factors);
        }
    }
    Err(invalid_equal_degree())
}

fn invalid_equal_degree() -> PolyError {
    PolyError::Value("could not split the polynomial into factors of the claimed degree".into())
}

/// `gf_ddf_shoup(f, p, K)`: distinct-degree factorization (Kaltofen-Shoup).
pub fn gf_ddf_shoup(f: &[u64], p: u64) -> PResult<Vec<(Gf, usize)>> {
    let n = gf_degree(f) as usize;
    let k = ((n / 2) as f64).sqrt().ceil() as usize;
    let mut f = f.to_vec();
    let b = gf_frobenius_monomial_base(&f, p)?;
    let h = gf_frobenius_map(&[1, 0], &f, &b, p)?;
    // U[i] = x**(p**i)
    let mut uu = vec![vec![1, 0], h];
    for i in 2..=k {
        let next = gf_frobenius_map(&uu[i - 1], &f, &b, p)?;
        uu.push(next);
    }
    uu.truncate(k + 1);
    let h = uu[k].clone();
    uu.truncate(k);
    // V[i] = x**(p**(k*(i+1)))
    let mut vv = vec![h.clone()];
    for i in 1..k {
        within_work()?;
        let next = gf_compose_mod(&vv[i - 1], &h, &f, p)?;
        vv.push(next);
    }
    let mut factors = vec![];
    for (i, v) in vv.iter().enumerate() {
        within_work()?;
        let mut h = vec![1];
        for u in &uu {
            h = gf_rem(&gf_mul(&h, &gf_sub(v, u, p), p), &f, p)?;
        }
        let mut g = gf_gcd(&f, &h, p)?;
        f = gf_quo(&f, &g, p)?;
        let mut j = k as i64 - 1;
        for u in uu.iter().rev() {
            let h = gf_sub(v, u, p);
            let ff = gf_gcd(&g, &h, p)?;
            if ff != [1] {
                factors.push((ff.clone(), (k * (i + 1)) as i64 - j));
            }
            g = gf_quo(&g, &ff, p)?;
            j -= 1;
        }
    }
    let mut out: Vec<(Gf, usize)> = factors.into_iter().map(|(f, d)| (f, d as usize)).collect();
    if f != [1] {
        let d = gf_degree(&f) as usize;
        out.push((f, d));
    }
    Ok(out)
}

/// `gf_edf_shoup(f, n, p, K)`: equal-degree factorization (Shoup).
pub fn gf_edf_shoup(f: &[u64], n: usize, p: u64) -> PResult<Vec<Gf>> {
    // SymPy recurses on the whole polynomial when a random split is
    // trivial; that retry is a loop here. A polynomial violating the
    // equal-degree precondition (e.g. an irreducible of degree above `n`)
    // never splits: SymPy recurses until its recursion limit, and this
    // fails as `gf_edf_zassenhaus` does instead.
    let mut f = f.to_vec();
    for _ in 0..EDF_SHOUP_RETRIES {
        within_work()?;
        let big_n = gf_degree(&f);
        if big_n <= 0 {
            return Ok(vec![]);
        }
        if big_n as usize <= n {
            return Ok(vec![f]);
        }
        if n == 0 {
            // No factor has degree zero (SymPy's trace map never ends).
            return Err(PolyError::Value(
                "equal-degree factorization needs a positive degree".into(),
            ));
        }
        if big_n as usize % n != 0 {
            return Err(invalid_equal_degree());
        }
        let x = [1, 0];
        let r = gf_random(big_n as usize - 1, p);
        let parts = if p == 2 {
            let h = gf_pow_mod(&x, p, &f, p)?;
            let hh = gf_trace_map(&r, &h, &x, n - 1, &f, p)?.1;
            let h1 = gf_gcd(&f, &hh, p)?;
            let h2 = gf_quo(&f, &h1, p)?;
            vec![h1, h2]
        } else {
            let b = gf_frobenius_monomial_base(&f, p)?;
            let hh = gf_trace_map_frob(&r, n, &f, &b, p)?;
            let h = gf_pow_mod(&hh, (p - 1) / 2, &f, p)?;
            let h1 = gf_gcd(&f, &h, p)?;
            let h2 = gf_gcd(&f, &gf_sub_ground(&h, 1, p), p)?;
            let h3 = gf_quo(&f, &gf_mul(&h1, &h2, p), p)?;
            vec![h1, h2, h3]
        };
        // A trivial split leaves one full-degree part and constants, which
        // contribute no factors: recurse (here: retry) on that part alone.
        if let Some(whole) = parts.iter().find(|h| gf_degree(h) == big_n) {
            f = whole.clone();
            continue;
        }
        let mut factors = vec![];
        for h in &parts {
            factors.extend(gf_edf_shoup(h, n, p)?);
        }
        sort_factors(&mut factors);
        return Ok(factors);
    }
    Err(invalid_equal_degree())
}

/// Trivial random splits `gf_edf_shoup` retries before giving up. Each
/// retry of a valid input fails with probability at most 1/2, so a valid
/// input reaches this bound with probability at most 2^-1000.
const EDF_SHOUP_RETRIES: usize = 1000;

/// `gf_zassenhaus(f, p, K)` and `gf_shoup(f, p, K)`.
pub fn gf_zassenhaus(f: &[u64], p: u64) -> PResult<Vec<Gf>> {
    let mut factors = vec![];
    for (factor, n) in gf_ddf_zassenhaus(f, p)? {
        factors.extend(gf_edf_zassenhaus(&factor, n, p)?);
    }
    sort_factors(&mut factors);
    Ok(factors)
}

pub fn gf_shoup(f: &[u64], p: u64) -> PResult<Vec<Gf>> {
    let mut factors = vec![];
    for (factor, n) in gf_ddf_shoup(f, p)? {
        factors.extend(gf_edf_shoup(&factor, n, p)?);
    }
    sort_factors(&mut factors);
    Ok(factors)
}

/// A `GF_FACTOR_METHOD`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GfFactorMethod {
    Berlekamp,
    #[default]
    Zassenhaus,
    Shoup,
}

impl GfFactorMethod {
    /// The method named `m`.
    pub fn from_name(m: &str) -> Option<GfFactorMethod> {
        Some(match m {
            "berlekamp" => GfFactorMethod::Berlekamp,
            "zassenhaus" => GfFactorMethod::Zassenhaus,
            "shoup" => GfFactorMethod::Shoup,
            _ => return None,
        })
    }

    /// The configured `GF_FACTOR_METHOD`.
    pub fn configured() -> PResult<GfFactorMethod> {
        let m = crate::polyconfig::string("GF_FACTOR_METHOD");
        GfFactorMethod::from_name(&m).ok_or(PolyError::Other(format!("KeyError: {m}")))
    }
}

/// `gf_factor_sqf(f, p, K, method)`: factor a square-free `f`.
pub fn gf_factor_sqf(f: &[u64], p: u64, method: GfFactorMethod) -> PResult<(u64, Vec<Gf>)> {
    let (lc, f) = gf_monic(f, p)?;
    if gf_degree(&f) < 1 {
        return Ok((lc, vec![]));
    }
    let factors = match method {
        GfFactorMethod::Berlekamp => gf_berlekamp(&f, p)?,
        GfFactorMethod::Zassenhaus => gf_zassenhaus(&f, p)?,
        GfFactorMethod::Shoup => gf_shoup(&f, p)?,
    };
    Ok((lc, factors))
}

/// `gf_factor(f, p, K)`: `(lc, [(irreducible, multiplicity)])`.
pub fn gf_factor(f: &[u64], p: u64) -> PResult<(u64, Vec<(Gf, usize)>)> {
    let (lc, f) = gf_monic(f, p)?;
    if gf_degree(&f) < 1 {
        return Ok((lc, vec![]));
    }
    let mut factors = vec![];
    for (g, n) in gf_sqf_list(&f, p)?.1 {
        for h in gf_factor_sqf(&g, p, GfFactorMethod::configured()?)?.1 {
            factors.push((h, n));
        }
    }
    sort_factors_multiple(&mut factors);
    Ok((lc, factors))
}

/// `gf_value(f, a)`: evaluate over `ZZ`, without reduction.
pub fn gf_value(f: &[BigInt], a: &BigInt) -> BigInt {
    f.iter().fold(BigInt::zero(), |r, c| r * a + c)
}

#[cfg(test)]
mod inverse_tests;
#[cfg(test)]
mod small_frobenius_tests;
