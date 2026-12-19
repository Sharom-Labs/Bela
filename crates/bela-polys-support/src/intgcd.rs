//! Integer gcd by Lehmer's algorithm (Knuth, TAOCP vol. 2, 4.5.2,
//! Algorithm L), as CPython's `math.gcd` uses for large integers.
//!
//! `num-bigint`'s gcd is Stein's binary algorithm, which is quadratic in
//! bit operations and dominated polynomial gcds over `QQ`; Lehmer's does
//! most of the work on 63-bit leading digits instead, applying each
//! step's cofactors to both numbers' 64-bit limbs in one in-place pass.

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{One as _, ToPrimitive as _, Zero as _};

/// `gcd(a, b)`, nonnegative.
pub fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
    BigInt::from_biguint(Sign::Plus, gcd_uint(a.magnitude(), b.magnitude()))
}

/// `lcm(a, b)`, nonnegative (zero if either is zero).
pub fn lcm(a: &BigInt, b: &BigInt) -> BigInt {
    if a.is_zero() || b.is_zero() {
        return BigInt::zero();
    }
    let g = gcd(a, b);
    (a / g * b).abs_owned()
}

trait AbsOwned {
    fn abs_owned(self) -> Self;
}

impl AbsOwned for BigInt {
    fn abs_owned(self) -> Self {
        if self.sign() == Sign::Minus {
            -self
        } else {
            self
        }
    }
}

/// `gcd(a, b)` of magnitudes: Lehmer's algorithm on 64-bit limbs.
pub fn gcd_uint(a: &BigUint, b: &BigUint) -> BigUint {
    // Integer coefficients commonly have denominator one. Neither a binary
    // walk nor cloning/reducing a large numerator is needed for this case.
    if a.is_one() || b.is_one() {
        return BigUint::one();
    }
    if a.bits() <= 64 && b.bits() <= 64 {
        return BigUint::from(gcd_u64(a.to_u64().unwrap(), b.to_u64().unwrap()));
    }
    if a == b {
        return a.clone();
    }
    let (u, v) = if a >= b { (a, b) } else { (b, a) };
    if v.bits() <= 64 {
        return gcd_small(u, v);
    }
    let mut u: Vec<u64> = u.iter_u64_digits().collect();
    let mut v: Vec<u64> = v.iter_u64_digits().collect();
    lehmer_limbs(&mut u, &mut v);
    gcd_small(&to_biguint(&u), &to_biguint(&v))
}

/// `gcd(u, v)` for `u >= v` with `v` of at most 64 bits.
fn gcd_small(u: &BigUint, v: &BigUint) -> BigUint {
    if v.is_zero() {
        return u.clone();
    }
    let vs = v.to_u64().expect("64 bits");
    let us = (u % vs).to_u64().expect("below v");
    BigUint::from(gcd_u64(vs, us))
}

fn to_biguint(limbs: &[u64]) -> BigUint {
    let mut digits = Vec::with_capacity(limbs.len() * 2);
    for &l in limbs {
        digits.push(l as u32);
        digits.push((l >> 32) as u32);
    }
    BigUint::new(digits)
}

fn bits(limbs: &[u64]) -> u64 {
    match limbs.last() {
        Some(&top) => limbs.len() as u64 * 64 - u64::from(top.leading_zeros()),
        None => 0,
    }
}

fn normalize(limbs: &mut Vec<u64>) {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
}

/// The low 64 bits of `limbs >> shift`.
fn bits_at(limbs: &[u64], shift: u64) -> u64 {
    let (i, off) = ((shift / 64) as usize, shift % 64);
    let lo = limbs.get(i).copied().unwrap_or(0) >> off;
    if off == 0 {
        lo
    } else {
        lo | (limbs.get(i + 1).copied().unwrap_or(0) << (64 - off))
    }
}

/// One row of a cofactor matrix, `p*u + q*v` with `p`, `q` of opposite
/// signs: the multiplier of the positive term, whether that term is `u`,
/// and the multiplier of the negative one.
fn row(p: i128, q: i128) -> Option<(u64, bool, u64)> {
    let (pm, qm) = (
        u64::try_from(p.unsigned_abs()).ok()?,
        u64::try_from(q.unsigned_abs()).ok()?,
    );
    match (p >= 0, q >= 0) {
        (true, false) => Some((pm, true, qm)),
        (false, true) => Some((qm, false, pm)),
        _ => None,
    }
}

/// `(u, v) <- (a*u + b*v, c*u + d*v)` in place, in one pass over the
/// limbs, for word-sized cofactors of opposite signs in each row (both
/// results known nonnegative); `false` (nothing changed) otherwise.
/// Each output limb depends only on the input limbs at or below it, so
/// both inputs are overwritten as they are read.
fn apply_cofactors(u: &mut Vec<u64>, v: &mut Vec<u64>, [a, b, c, d]: [i128; 4]) -> bool {
    let (Some((p1, u1, n1)), Some((p2, u2, n2))) = (row(a, b), row(c, d)) else {
        return false;
    };
    let len = u.len().max(v.len());
    u.resize(len, 0);
    v.resize(len, 0);
    // carries of the positive and negative products, and the borrow
    let (mut cp1, mut cn1, mut b1) = (0u128, 0u128, 0u64);
    let (mut cp2, mut cn2, mut b2) = (0u128, 0u128, 0u64);
    for i in 0..len {
        let (x, y) = (u128::from(u[i]), u128::from(v[i]));
        let (pos1, neg1) = if u1 { (x, y) } else { (y, x) };
        let (pos2, neg2) = if u2 { (x, y) } else { (y, x) };
        let t = u128::from(p1) * pos1 + cp1;
        let s = u128::from(n1) * neg1 + cn1;
        (cp1, cn1) = (t >> 64, s >> 64);
        let (r, o1) = (t as u64).overflowing_sub(s as u64);
        let (r, o2) = r.overflowing_sub(b1);
        b1 = u64::from(o1 || o2);
        u[i] = r;
        let t = u128::from(p2) * pos2 + cp2;
        let s = u128::from(n2) * neg2 + cn2;
        (cp2, cn2) = (t >> 64, s >> 64);
        let (r, o1) = (t as u64).overflowing_sub(s as u64);
        let (r, o2) = r.overflowing_sub(b2);
        b2 = u64::from(o1 || o2);
        v[i] = r;
    }
    // The results are nonnegative: what is left over is their top limbs.
    u.push((cp1 as u64).wrapping_sub(cn1 as u64).wrapping_sub(b1));
    v.push((cp2 as u64).wrapping_sub(cn2 as u64).wrapping_sub(b2));
    normalize(u);
    normalize(v);
    true
}

/// One Euclidean step `(u, v) <- (v, u mod v)` on limbs.
fn euclid_step(u: &mut Vec<u64>, v: &mut Vec<u64>) {
    let r = to_biguint(u) % to_biguint(v);
    *u = std::mem::take(v);
    *v = r.iter_u64_digits().collect();
    normalize(v);
}

/// Lehmer's reduction of `u >= v` (normalized limbs) until `v` fits in
/// 64 bits; `gcd(u, v)` is unchanged. The leading 63 bits drive the
/// single-precision steps; the cofactors are applied in one pass.
fn lehmer_limbs(u: &mut Vec<u64>, v: &mut Vec<u64>) {
    while bits(v) > 64 {
        let n = bits(u);
        if n - bits(v) > 32 {
            euclid_step(u, v);
            continue;
        }
        // The wide inner loop costs more per pass (128-bit arithmetic);
        // it pays off once the passes over the limbs dominate.
        let cofactors = if v.len() > WIDE_LIMBS {
            lehmer_cofactors_wide(u, v)
        } else {
            lehmer_cofactors(u, v)
        };
        let Some([a0, b0, c0, d0]) = cofactors else {
            euclid_step(u, v);
            continue;
        };
        if !apply_cofactors(u, v, [a0, b0, c0, d0]) {
            let (bu, bv) = (to_biguint(u), to_biguint(v));
            let (nu, nv) = (lin_big(&bu, &bv, a0, b0), lin_big(&bu, &bv, c0, d0));
            *u = nu.iter_u64_digits().collect();
            *v = nv.iter_u64_digits().collect();
        }
    }
}

/// Operand length (in limbs) from which [`lehmer_cofactors_wide`] wins.
const WIDE_LIMBS: usize = 256;

/// [`lehmer_cofactors`] on the leading 125 bits ("double-digit" Lehmer):
/// about twice the steps per pass, with cofactors still within a word
/// (or the caller's wide fallback).
fn lehmer_cofactors_wide(u: &[u64], v: &[u64]) -> Option<[i128; 4]> {
    let shift = bits(u).saturating_sub(125);
    let wide = |l: &[u64]| i128::from(bits_at(l, shift)) | i128::from(bits_at(l, shift + 64)) << 64;
    let (mut x, mut y) = (wide(u), wide(v));
    let (mut a0, mut b0, mut c0, mut d0) = (1i128, 0i128, 0i128, 1i128);
    // nonnegative operands below 2^126
    let div = |n: i128, d: i128| -> i128 {
        if let (Ok(n), Ok(d)) = (u64::try_from(n), u64::try_from(d)) {
            return i128::from(n / d);
        }
        if n < d {
            return 0;
        }
        if n >> 3 < d {
            let (mut q, mut r) = (1, n - d);
            while r >= d {
                (q, r) = (q + 1, r - d);
            }
            return q;
        }
        n / d
    };
    loop {
        let (yc, yd) = (y + c0, y + d0);
        if yc <= 0 || yd <= 0 || x + a0 < 0 || x + b0 < 0 {
            break;
        }
        let q = div(x + a0, yc);
        if q != div(x + b0, yd) {
            break;
        }
        let (Some(qc), Some(qd)) = (q.checked_mul(c0), q.checked_mul(d0)) else {
            break;
        };
        // the cofactors must stay within a word for the in-place pass
        if (a0 - qc).unsigned_abs() >= 1 << 64 || (b0 - qd).unsigned_abs() >= 1 << 64 {
            break;
        }
        (a0, c0) = (c0, a0 - qc);
        (b0, d0) = (d0, b0 - qd);
        (x, y) = (y, x - q * y);
    }
    (b0 != 0).then_some([a0, b0, c0, d0])
}

/// The cofactors of one Lehmer pass on `u >= v` (normalized limbs of
/// nearly equal length): the single-precision Euclidean steps on the
/// leading 63 bits whose quotients are certain (Knuth's condition), as
/// `[a, b, c, d]` for `(a*u + b*v, c*u + d*v)`; `None` when not even one
/// step is certain.
fn lehmer_cofactors(u: &[u64], v: &[u64]) -> Option<[i128; 4]> {
    let shift = bits(u) - 63;
    let mut x = i128::from(bits_at(u, shift));
    let mut y = i128::from(bits_at(v, shift));
    let (mut a0, mut b0, mut c0, mut d0) = (1i128, 0i128, 0i128, 1i128);
    let div = |n: i128, d: i128| -> i128 {
        match (u64::try_from(n), u64::try_from(d)) {
            (Ok(n), Ok(d)) => i128::from(n / d),
            _ => n / d,
        }
    };
    loop {
        let (yc, yd) = (y + c0, y + d0);
        if yc <= 0 || yd <= 0 || x + a0 < 0 || x + b0 < 0 {
            break;
        }
        let q = div(x + a0, yc);
        if q != div(x + b0, yd) {
            break;
        }
        (a0, c0) = (c0, a0 - q * c0);
        (b0, d0) = (d0, b0 - q * d0);
        (x, y) = (y, x - q * y);
    }
    (b0 != 0).then_some([a0, b0, c0, d0])
}

/// `p*u + q*v`, which is nonnegative.
fn lin_big(u: &BigUint, v: &BigUint, p: i128, q: i128) -> BigUint {
    let pu = u * p.unsigned_abs();
    let qv = v * q.unsigned_abs();
    match (p >= 0, q >= 0) {
        (true, true) => pu + qv,
        (true, false) => pu - qv,
        (false, true) => qv - pu,
        (false, false) => unreachable!("negative combination"),
    }
}
/// Stein's binary gcd on machine words.
fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }
    let shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    loop {
        b >>= b.trailing_zeros();
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        b -= a;
        if b == 0 {
            return a << shift;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_integer::Integer;

    #[test]
    fn trivial_operands_match_independent_gcd_across_signs_and_widths() {
        for bits in [0, 1, 31, 32, 63, 64, 65, 128, 257, 1024, 4096] {
            let n: BigInt = (BigInt::one() << bits) - 1;
            for a in [&n, &-&n] {
                for b in [BigInt::zero(), BigInt::one(), -BigInt::one(), a.clone(), -a] {
                    assert_eq!(gcd(a, &b), a.gcd(&b));
                    assert_eq!(gcd(&b, a), b.gcd(a));
                }
            }
        }
    }

    #[test]
    fn matches_binary_gcd() {
        let mut x = BigInt::from(1u64);
        let mut seeds = vec![];
        for i in 0..200u64 {
            x = &x * 6364136223846793005u64 + 1442695040888963407u64 + i;
            x %= BigInt::from(1u8) << (64 + (i % 7) * 97);
            seeds.push(x.clone());
        }
        for w in seeds.windows(3) {
            let (a, b, c) = (&w[0], &w[1], &w[2]);
            for (p, q) in [
                (a * c, b * c),
                (a.clone(), b.clone()),
                (a * b, -(b * c)),
                (a.clone(), BigInt::zero()),
            ] {
                assert_eq!(gcd(&p, &q), p.gcd(&q), "gcd({p}, {q})");
                assert_eq!(lcm(&p, &q), p.lcm(&q), "lcm({p}, {q})");
            }
        }
    }

    #[test]
    fn matches_binary_gcd_on_large_operands() {
        let mut x = BigInt::from(7u64);
        let mut next = |bits: u64| {
            let mut r = BigInt::zero();
            while r.bits() < bits {
                x = (&x * 6364136223846793005u64 + 1442695040888963407u64)
                    % (BigInt::one() << 64u32);
                r = (r << 64u32) + &x;
            }
            let extra = r.bits() - bits;
            r >> extra
        };
        // (i up to 450: operands past `WIDE_LIMBS` limbs too)
        for i in (0..60u64).chain([200, 300, 450]) {
            let (a, b, c) = (
                next(500 + 97 * i),
                next(300 + 61 * i),
                next(64 + 131 * (i % 9)),
            );
            for (p, q) in [
                (&a * &c, &b * &c),
                (a.clone(), b.clone()),
                (&a * &b * &c, &c * &c),
            ] {
                assert_eq!(gcd(&p, &q), p.gcd(&q));
            }
        }
    }
}
