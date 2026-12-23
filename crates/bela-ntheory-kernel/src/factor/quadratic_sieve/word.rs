//! Arithmetic on machine words and on short little-endian digit arrays:
//! square roots and inverses modulo a factor-base prime, and the remainders
//! and exact divisions of trial division.

use num_bigint::BigUint;

/// `b**e mod p` for `p < 2**32`.
pub(super) fn power_mod(mut base: u64, mut exponent: u64, modulus: u64) -> u64 {
    let mut result = 1 % modulus;
    base %= modulus;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = result * base % modulus;
        }
        base = base * base % modulus;
        exponent >>= 1;
    }
    result
}

/// Whether `r` is a nonzero square modulo the odd prime `p < 2**32`.
pub(super) fn is_square_residue(r: u64, p: u64) -> bool {
    power_mod(r, (p - 1) / 2, p) == 1
}

/// A square root of the square `r` modulo the prime `p < 2**32`
/// (Tonelli and Shanks).
pub(super) fn square_root_mod(r: u64, p: u64) -> u64 {
    let r = r % p;
    if p == 2 || r == 0 {
        return r;
    }
    if p % 4 == 3 {
        return power_mod(r, p.div_ceil(4), p);
    }
    let mut q = p - 1;
    let mut s = 0;
    while q % 2 == 0 {
        q /= 2;
        s += 1;
    }
    let mut nonresidue = 2;
    while is_square_residue(nonresidue, p) {
        nonresidue += 1;
    }
    let mut m = s;
    let mut c = power_mod(nonresidue, q, p);
    let mut t = power_mod(r, q, p);
    let mut root = power_mod(r, q.div_ceil(2), p);
    while t != 1 {
        let mut i = 0;
        let mut square = t;
        while square != 1 {
            square = square * square % p;
            i += 1;
        }
        let mut b = c;
        for _ in 0..m - i - 1 {
            b = b * b % p;
        }
        m = i;
        c = b * b % p;
        t = t * c % p;
        root = root * b % p;
    }
    root
}

/// The inverse of `a` modulo `p`, for `a` prime to `p`.
pub(super) fn inverse_mod(a: u64, p: u64) -> u64 {
    let (mut old_r, mut r) = (a as i64 % p as i64, p as i64);
    let (mut old_s, mut s) = (1i64, 0i64);
    while r != 0 {
        let quotient = old_r / r;
        (old_r, r) = (r, old_r - quotient * r);
        (old_s, s) = (s, old_s - quotient * s);
    }
    old_s.rem_euclid(p as i64) as u64
}

/// `n mod p` for `n` given by its 32-bit digits (least significant first).
#[inline]
pub(super) fn digits_mod(digits: &[u32], p: u32) -> u32 {
    let p = u64::from(p);
    let mut remainder = 0u64;
    for &digit in digits.iter().rev() {
        remainder = ((remainder << 32) | u64::from(digit)) % p;
    }
    remainder as u32
}

/// `n mod p` for a big `n`.
pub(super) fn big_mod(n: &BigUint, p: u32) -> u32 {
    digits_mod(&n.to_u32_digits(), p)
}

/// Divides the digits by `p` in place when `p` divides them; the trailing
/// zero digits are dropped. Returns whether `p` divided.
#[inline]
pub(super) fn divide_if_divisible(digits: &mut Vec<u32>, p: u32) -> bool {
    if digits_mod(digits, p) != 0 {
        return false;
    }
    let p = u64::from(p);
    let mut remainder = 0u64;
    for digit in digits.iter_mut().rev() {
        let current = (remainder << 32) | u64::from(*digit);
        *digit = (current / p) as u32;
        remainder = current % p;
    }
    while digits.last() == Some(&0) {
        digits.pop();
    }
    true
}

/// The value of at most two digits, or `None` when there are more.
pub(super) fn digits_value(digits: &[u32]) -> Option<u64> {
    match digits {
        [] => Some(0),
        [low] => Some(u64::from(*low)),
        [low, high] => Some(u64::from(*low) | (u64::from(*high) << 32)),
        _ => None,
    }
}
