//! The strong probable-prime tests for moduli of more than one word on
//! [`ModRing`] residues: Miller-Rabin with a word base, and the Lucas tests
//! by the `V`-only ladder.
//!
//! The ladder keeps `V_j, V_{j+1}` and `Q^j` (one product and two squares
//! per bit of `k`) and never forms `U_k`: for `gcd(D, n) = 1`,
//! `D U_k = 2 V_{k+1} - P V_k`, so `U_k = 0 (mod n)` exactly when the right
//! side vanishes. These decide the same as SymPy's `_lucas_sequence`
//! formulas, which keep `U` and halve modulo `n` at every set bit.

use num_bigint::BigUint;

use crate::util::ModRing;

/// `V_k, V_{k+1}, Q^k` modulo the ring's modulus, as representations.
fn lucas_v(r: &mut ModRing, p: u64, q: i64, k: &BigUint) -> (Vec<u64>, Vec<u64>, Vec<u64>) {
    let n = r.n();
    let one = r.one();
    let mut two = one.clone();
    r.add_assign(&mut two, &one);
    // j = 0: V_0 = 2, V_1 = P, Q^0 = 1.
    let mut v0 = two;
    let mut v1 = one.clone();
    r.mul_word_assign(&mut v1, p);
    let mut qk = one;
    let mut odd = vec![0u64; n];
    let mut tmp = vec![0u64; n];
    let mut qj1 = vec![0u64; n];
    for i in (0..k.bits()).rev() {
        // V_{2j+1} = V_j V_{j+1} - P Q^j.
        r.mul(&mut odd, &v0, &v1);
        tmp.copy_from_slice(&qk);
        r.mul_word_assign(&mut tmp, p);
        r.sub_assign(&mut odd, &tmp);
        if k.bit(i) {
            // V_{2j+2} = V_{j+1}^2 - 2 Q^{j+1}; Q^{2j+1} = (Q^j)^2 Q.
            qj1.copy_from_slice(&qk);
            r.mul_signed_assign(&mut qj1, q);
            r.sqr(&mut tmp, &v1);
            r.sub_assign(&mut tmp, &qj1);
            r.sub_assign(&mut tmp, &qj1);
            v1.copy_from_slice(&tmp);
            v0.copy_from_slice(&odd);
            r.sqr_in_place(&mut qk, &mut tmp);
            r.mul_signed_assign(&mut qk, q);
        } else {
            // V_{2j} = V_j^2 - 2 Q^j; Q^{2j} = (Q^j)^2.
            r.sqr(&mut tmp, &v0);
            r.sub_assign(&mut tmp, &qk);
            r.sub_assign(&mut tmp, &qk);
            v0.copy_from_slice(&tmp);
            v1.copy_from_slice(&odd);
            r.sqr_in_place(&mut qk, &mut tmp);
        }
    }
    (v0, v1, qk)
}

/// Whether `U_k = 0`, from `2 V_{k+1} - P V_k` (`gcd(D, n) = 1`).
fn u_vanishes(r: &ModRing, p: u64, vk: &[u64], vk1: &[u64]) -> bool {
    let mut lhs = vk1.to_vec();
    r.add_assign(&mut lhs, vk1);
    let mut pv = vk.to_vec();
    r.mul_word_assign(&mut pv, p);
    lhs == pv
}

fn is_zero(a: &[u64]) -> bool {
    a.iter().all(|&w| w == 0)
}

/// `n - 1 = 2^s d` with `d` odd.
fn split(m: &BigUint) -> (u64, BigUint) {
    let s = m.trailing_zeros().unwrap_or(0);
    (s, m >> s)
}

/// The strong probable-prime test to the word base `a` for odd
/// `n >= 2^64` (`_is_strong_prp`).
pub(super) fn strong_prp_word(n: &BigUint, a: u64) -> bool {
    let mut r = ModRing::new(n);
    let (s, d) = split(&(n - 1u32));
    let mut x = r.pow_word(a, &d);
    let one = r.one();
    let mut minus_one = one.clone();
    r.neg_assign(&mut minus_one);
    if x == one || x == minus_one {
        return true;
    }
    let mut tmp = vec![0u64; r.n()];
    for _ in 1..s {
        r.sqr_in_place(&mut x, &mut tmp);
        if x == minus_one {
            return true;
        }
        if x == one {
            return false;
        }
    }
    false
}

/// The strong Lucas test with parameters `(1, q)` for odd `n >= 2^64`
/// coprime to `D = 1 - 4 q` (`is_strong_selfridge_prp` past its checks).
pub(super) fn strong_lucas(n: &BigUint, q: i64) -> bool {
    let mut r = ModRing::new(n);
    let (s, k) = split(&(n + 1u32));
    let (mut v, v1, mut qk) = lucas_v(&mut r, 1, q, &k);
    if is_zero(&v) || u_vanishes(&r, 1, &v, &v1) {
        return true;
    }
    let mut tmp = vec![0u64; r.n()];
    for _ in 1..s {
        r.sqr_in_place(&mut v, &mut tmp);
        r.sub_assign(&mut v, &qk);
        r.sub_assign(&mut v, &qk);
        if is_zero(&v) {
            return true;
        }
        r.sqr_in_place(&mut qk, &mut tmp);
    }
    false
}

/// The Lucas test `U_{n+1} = 0` with parameters `(1, q)` for odd
/// `n >= 2^64` coprime to `D` (`is_selfridge_prp` past its checks).
pub(super) fn lucas(n: &BigUint, q: i64) -> bool {
    let mut r = ModRing::new(n);
    let (v, v1, _) = lucas_v(&mut r, 1, q, &(n + 1u32));
    u_vanishes(&r, 1, &v, &v1)
}

/// The extra strong Lucas test with parameters `(p, 1)` for odd
/// `n >= 2^64` coprime to `D = p^2 - 4` (`is_extra_strong_lucas_prp` past
/// its checks).
pub(super) fn extra_strong_lucas(n: &BigUint, p: u64) -> bool {
    let mut r = ModRing::new(n);
    let (s, k) = split(&(n + 1u32));
    let (mut v, v1, _) = lucas_v(&mut r, p, 1, &k);
    let one = r.one();
    let mut two = one.clone();
    r.add_assign(&mut two, &one);
    let mut minus_two = two.clone();
    r.neg_assign(&mut minus_two);
    if u_vanishes(&r, p, &v, &v1) && (v == two || v == minus_two) {
        return true;
    }
    let mut tmp = vec![0u64; r.n()];
    for _ in 1..s {
        if is_zero(&v) {
            return true;
        }
        r.sqr_in_place(&mut v, &mut tmp);
        r.sub_assign(&mut v, &two);
    }
    false
}

#[cfg(test)]
mod tests;
