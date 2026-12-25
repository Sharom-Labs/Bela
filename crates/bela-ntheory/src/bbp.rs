//! `sympy.ntheory.bbp_pi`: hexadecimal digits of pi from position `n` by
//! the Bailey-Borwein-Plouffe formula.

use num_bigint::{BigInt, BigUint};
use num_traits::{One as _, Zero as _};

/// Exact floor(numerator * 2^shift / denominator). Long division of the
/// zero low limbs uses one reciprocal per denominator, not one wide
/// division per limb. The BBP accumulators retain their full precision.
fn scaled_ratio(numerator: u64, shift: u64, denominator: u64) -> BigInt {
    assert_ne!(denominator, 0, "zero denominator");
    if numerator == 0 {
        return BigInt::zero();
    }
    if denominator == 1 {
        return BigInt::from(numerator) << shift;
    }
    if shift <= 128 {
        return (BigInt::from(numerator) << shift) / denominator;
    }
    let d = u128::from(denominator);
    let inverse = u128::MAX / d;
    let head = u128::from(numerator) << (shift % 64);
    let quotient = head / d;
    let mut remainder = head % d;
    let words = usize::try_from(shift / 64).expect("shift too large");
    let len = words
        .checked_mul(2)
        .and_then(|n| n.checked_add(4))
        .expect("shift too large");
    let mut digits = vec![0u32; len];
    for i in 0..4 {
        digits[2 * words + i] = (quotient >> (32 * i)) as u32;
    }
    for i in (0..words).rev() {
        // remainder < d implies remainder*inverse < 2^128. With B=2^64,
        // q=floor(remainder*inverse/B) underestimates floor(remainder*B/d)
        // by at most one: 0 < B^2/d - inverse <= 1 and remainder/B < 1.
        let mut q = (u128::from(remainder as u64) * inverse) >> 64;
        remainder = (remainder << 64) - q * d;
        if remainder >= d {
            remainder -= d;
            q += 1;
        }
        digits[2 * i] = q as u32;
        digits[2 * i + 1] = (q >> 32) as u32;
    }
    BigInt::from(BigUint::new(digits))
}

fn dn(n: u64, prec: u64) -> u64 {
    let n = n + 1;
    (u64::BITS - (n + prec).leading_zeros() - 1) as u64 / 4 + prec + 3
}

fn series(j: u64, n: u64, prec: u64) -> BigInt {
    let d4 = 4 * dn(n, prec);
    let mut s = BigInt::zero();
    let mut d = j;
    for k in 0..=n {
        // All three modular-power operands already fit in a word. Keep
        // the exact wide accumulator below, but avoid BigInt powers here.
        let r = crate::util::powmod64(16, n - k, d);
        s += scaled_ratio(r, d4, d);
        d += 8;
    }
    let mut t = BigInt::zero();
    let mut e = d4 as i64 - 4;
    let mut d = 8 * (n + 1) + j;
    while e >= 0 {
        let dt = scaled_ratio(1, e as u64, d);
        if dt.is_zero() {
            break;
        }
        t += dt;
        e -= 4;
        d += 8;
    }
    s + t
}

/// `pi_hex_digits(n, prec)`: `prec` hex digits of pi starting at the
/// `n`th (`n = 0` is the leading 3).
/// The largest digit position `pi_hex_digits` computes: the series runs `n`
/// modular exponentiations, so larger positions cannot finish (SymPy's
/// loop does not return either). Callers check this before computing.
pub const MAX_PI_HEX_POSITION: u64 = 1 << 53;

/// The largest `prec`: each extra digit costs a pass over integers of
/// `4 * prec` bits, and the result is a string of `prec` characters.
pub const MAX_PI_HEX_PREC: u64 = 1 << 32;

/// `n` and `prec` of `pi_hex_digits` within the computable limits, or the
/// reason they are not.
pub fn pi_hex_digits_limits(
    n: &num_bigint::BigInt,
    prec: &num_bigint::BigInt,
) -> Result<(u64, u64), String> {
    use num_traits::ToPrimitive as _;
    let n = n
        .to_u64()
        .filter(|&n| n <= MAX_PI_HEX_POSITION)
        .ok_or_else(|| format!("n = {n} is too large: positions up to 2**53 are computable"))?;
    let prec = prec
        .to_u64()
        .filter(|&p| p <= MAX_PI_HEX_PREC)
        .ok_or_else(|| {
            format!("prec = {prec} is too large: at most 2**32 digits are computable")
        })?;
    Ok((n, prec))
}

pub fn pi_hex_digits(n: u64, prec: u64) -> String {
    if prec == 0 {
        return String::new();
    }
    // n -= 1, computed in the signed domain: n = 0 means position -1.
    let (a, j) = ([4i64, 2, 1, 1], [1u64, 4, 5, 6]);
    let nn = n.wrapping_sub(1);
    let (dval, x) = if n == 0 {
        let d = dn_signed(-1, prec);
        (d, combine(&a, &j, None, prec))
    } else {
        (dn(nn, prec), combine(&a, &j, Some(nn), prec))
    };
    let mask: BigInt = (BigInt::one() << (4 * dval)) - 1;
    let x = x & mask;
    let v: BigInt = x >> (4 * (dval - prec));
    format!("{:0width$x}", v, width = prec as usize)
}

fn dn_signed(n: i64, prec: u64) -> u64 {
    let n = (n + 1) as u64;
    (u64::BITS - (n + prec).leading_zeros() - 1) as u64 / 4 + prec + 3
}

fn combine(a: &[i64; 4], j: &[u64; 4], n: Option<u64>, prec: u64) -> BigInt {
    let s = |jj: u64| match n {
        Some(n) => series(jj, n, prec),
        None => series_neg(jj, prec),
    };
    BigInt::from(a[0]) * s(j[0])
        - BigInt::from(a[1]) * s(j[1])
        - BigInt::from(a[2]) * s(j[2])
        - BigInt::from(a[3]) * s(j[3])
}

/// `_series(j, -1, prec)`: no leading terms.
fn series_neg(j: u64, prec: u64) -> BigInt {
    let d4 = 4 * dn_signed(-1, prec);
    let mut t = BigInt::zero();
    let mut e = d4 as i64 - 4;
    let mut d = j;
    while e >= 0 {
        let dt = scaled_ratio(1, e as u64, d);
        if dt.is_zero() {
            break;
        }
        t += dt;
        e -= 4;
        d += 8;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reciprocal_scaled_ratios_match_bigint_division() {
        for d in [
            1,
            2,
            3,
            8,
            17,
            (1 << 32) - 1,
            (1 << 32) + 1,
            (1 << 63) + 9,
            u64::MAX,
        ] {
            for n in [0, 1, d - 1, d, u64::MAX] {
                for shift in [
                    0, 1, 63, 64, 65, 127, 128, 129, 191, 192, 255, 256, 513, 2048,
                ] {
                    let expected = (BigInt::from(n) << shift) / d;
                    assert_eq!(
                        scaled_ratio(n, shift, d),
                        expected,
                        "n={n}, shift={shift}, d={d}"
                    );
                }
            }
        }
    }

    fn original_series(j: u64, n: u64, prec: u64) -> BigInt {
        let d4 = 4 * dn(n, prec);
        let mut s = BigInt::zero();
        for k in 0..=n {
            let d = 8 * k + j;
            let r = BigInt::from(16u32).modpow(&BigInt::from(n - k), &BigInt::from(d));
            s += (r << d4) / d;
        }
        let mut e = d4 as i64 - 4;
        let mut d = 8 * (n + 1) + j;
        while e >= 0 {
            let term = (BigInt::one() << e as u64) / d;
            if term.is_zero() {
                break;
            }
            s += term;
            e -= 4;
            d += 8;
        }
        s
    }

    #[test]
    fn word_powers_and_reciprocals_preserve_full_bbp_sums() {
        for j in [1, 4, 5, 6] {
            for n in [0, 1, 7, 63, 127] {
                for prec in [0, 1, 13, 53, 129] {
                    assert_eq!(series(j, n, prec), original_series(j, n, prec));
                }
            }
        }
        assert_eq!(pi_hex_digits(0, 32), "3243f6a8885a308d313198a2e0370734");
        assert_eq!(pi_hex_digits(10000, 14), "68ac8fcfb8016c");
        assert_eq!(pi_hex_digits(0, 0), "");
    }
}
