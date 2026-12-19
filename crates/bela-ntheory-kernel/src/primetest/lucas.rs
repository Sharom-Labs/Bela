//! The Lucas-sequence tests of `sympy.ntheory.primetest`: the (strong,
//! extra strong) Lucas probable-prime tests, Proth's test and the
//! Lucas-Lehmer test for Mersenne numbers.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Zero as _};

use super::{chain, is_square, isprime, jacobi};
use crate::NResult;
use crate::util::PowMod as _;
use crate::util::{big, bit_scan1};
use num_traits::ToPrimitive as _;

/// The exponents `p` of the known Mersenne primes `2**p - 1`.
pub const MERSENNE_PRIME_EXPONENTS: [u64; 52] = [
    2, 3, 5, 7, 13, 17, 19, 31, 61, 89, 107, 127, 521, 607, 1279, 2203, 2281, 3217, 4253, 4423,
    9689, 9941, 11213, 19937, 21701, 23209, 44497, 86243, 110503, 132049, 216091, 756839, 859433,
    1257787, 1398269, 2976221, 3021377, 6972593, 13466917, 20996011, 24036583, 25964951, 30402457,
    32582657, 37156667, 42643801, 43112609, 57885161, 74207281, 77232917, 82589933, 136279841,
];

fn halve_mod(x: BigInt, n: &BigInt) -> BigInt {
    if x.is_odd() { (x + n) >> 1 } else { x >> 1 }
}

/// `_lucas_sequence(n, P, Q, k)`: `(U_k mod n, V_k mod n, Q**k mod n)`.
pub fn lucas_sequence(n: &BigInt, p: &BigInt, q: &BigInt, k: &BigInt) -> (BigInt, BigInt, BigInt) {
    if k.is_zero() {
        return (BigInt::zero(), big(2), BigInt::one());
    }
    let d: BigInt = p * p - 4 * q;
    let mut u = BigInt::one();
    let mut v = p.clone();
    let mut qk = q.mod_floor(n);
    let bits = k.bits();
    for i in (0..bits - 1).rev() {
        u = (&u * &v).mod_floor(n);
        v = (&v * &v - BigInt::from(2) * &qk).mod_floor(n);
        qk = (&qk * &qk).mod_floor(n);
        if k.bit(i) {
            let nu = &u * p + &v;
            let nv = &v * p + &u * &d;
            u = halve_mod(nu, n);
            v = halve_mod(nv, n);
            qk = (&qk * q).mod_floor(n);
        }
    }
    (u.mod_floor(n), v.mod_floor(n), qk)
}

/// `_lucas_extrastrong_params(n)`: `(D, P, Q)`, or `(0, 0, 0)`.
pub fn lucas_extrastrong_params(n: &BigInt) -> (BigInt, BigInt, BigInt) {
    let mut p = big(3);
    loop {
        let d: BigInt = &p * &p - 4;
        let j = jacobi(&d, n);
        if j == -1 {
            return (d, p, BigInt::one());
        }
        if j == 0 && !(d.mod_floor(n)).is_zero() {
            return (BigInt::zero(), BigInt::zero(), BigInt::zero());
        }
        p += 1;
    }
}

/// The Selfridge parameter `D` for odd `n`: `Ok(Some(D))`, `Ok(None)` when
/// `n` is shown composite on the way.
fn selfridge_d(n: &BigInt) -> NResult<Option<BigInt>> {
    let mut d = 5i64;
    while d < 1_000_000 {
        let dd = if d & 2 != 0 { -d } else { d };
        let db = big(dd);
        let j = jacobi(&db, n);
        if j == -1 {
            return Ok(Some(db));
        }
        if j == 0 && !db.mod_floor(n).is_zero() {
            return Ok(None);
        }
        if d == 13 && is_square(n) {
            return Ok(None);
        }
        d += 2;
    }
    Err("appropriate value for D cannot be found in is_selfridge_prp()".into())
}

/// `is_selfridge_prp(n)`: the Lucas probable-prime test with Selfridge's
/// parameters.
pub fn is_selfridge_prp(n: &BigInt) -> NResult<bool> {
    if *n < big(1) {
        return Err("is_selfridge_prp() requires 'n' be greater than 0".into());
    }
    if n.is_one() {
        return Ok(false);
    }
    if n.is_even() {
        return Ok(*n == big(2));
    }
    let Some(d) = selfridge_d(n)? else {
        return Ok(false);
    };
    let q: BigInt = (BigInt::from(1) - d).div_floor(&big(4));
    if n.bits() > 64
        && let Some(q) = q.to_i64()
    {
        return Ok(chain::lucas(n.magnitude(), q));
    }
    Ok(lucas_sequence(n, &BigInt::one(), &q, &(n + 1)).0.is_zero())
}

pub(crate) fn strong_selfridge_raw(n: &BigInt) -> NResult<bool> {
    let Some(d) = selfridge_d(n)? else {
        return Ok(false);
    };
    let q: BigInt = (BigInt::from(1) - d).div_floor(&big(4));
    if n.bits() > 64
        && let Some(q) = q.to_i64()
    {
        return Ok(chain::strong_lucas(n.magnitude(), q));
    }
    let np1: BigInt = n + 1;
    let s = bit_scan1(&np1);
    let (u, mut v, mut qk) = lucas_sequence(n, &BigInt::one(), &q, &(&np1 >> s));
    if u.is_zero() || v.is_zero() {
        return Ok(true);
    }
    for _ in 1..s {
        v = (&v * &v - BigInt::from(2) * &qk).mod_floor(n);
        if v.is_zero() {
            return Ok(true);
        }
        qk = (&qk * &qk) % n;
    }
    Ok(false)
}

/// `is_strong_selfridge_prp(n)`.
pub fn is_strong_selfridge_prp(n: &BigInt) -> NResult<bool> {
    if *n < big(1) {
        return Err("is_strong_selfridge_prp() requires 'n' be greater than 0".into());
    }
    if n.is_one() {
        return Ok(false);
    }
    if n.is_even() {
        return Ok(*n == big(2));
    }
    strong_selfridge_raw(n)
}

/// `is_extra_strong_lucas_prp(n)`.
pub fn is_extra_strong_lucas_prp(n: &BigInt) -> bool {
    if *n == big(2) {
        return true;
    }
    if *n < big(2) || n.is_even() || is_square(n) {
        return false;
    }
    let (d, p, q) = lucas_extrastrong_params(n);
    if d.is_zero() {
        return false;
    }
    if n.bits() > 64
        && let Some(p) = p.to_u64()
    {
        return chain::extra_strong_lucas(n.magnitude(), p);
    }
    let np1: BigInt = n + 1;
    let s = bit_scan1(&np1);
    let (u, mut v, _) = lucas_sequence(n, &p, &q, &(&np1 >> s));
    if u.is_zero() && (v == big(2) || v == n - 2) {
        return true;
    }
    for _ in 1..s {
        if v.is_zero() {
            return true;
        }
        v = (&v * &v - 2u32).mod_floor(n);
    }
    false
}

/// `proth_test(n)`: whether the Proth number `n` is prime.
pub fn proth_test(n: &BigInt) -> NResult<bool> {
    let err = || Err("n is not Proth number".to_string());
    if *n < big(3) {
        return err();
    }
    let m = bit_scan1(&(n - 1));
    let k: BigInt = n >> m;
    if m < k.bits() {
        return err();
    }
    if (n % 3u32).is_zero() {
        return Ok(*n == big(3));
    }
    let nm1: BigInt = n - 1;
    if !(&k % 3u32).is_zero() {
        return Ok(big(3).pow_mod(&(n >> 1), n) == nm1);
    }
    if is_square(n) {
        return Ok(false);
    }
    let mut a = big(5);
    while a < *n {
        let j = jacobi(&a, n);
        if j == -1 {
            return Ok(a.pow_mod(&(n >> 1), n) == nm1);
        }
        if j == 0 {
            return Ok(false);
        }
        a += 1;
    }
    Ok(false)
}

/// `_lucas_lehmer_primality_test(p)`: whether `2**p - 1` is prime, for an
/// odd prime `p`.
pub fn lucas_lehmer_primality_test(p: u64) -> bool {
    let m: BigInt = (BigInt::one() << p) - 1;
    let mut v = big(4);
    for _ in 0..p.saturating_sub(2) {
        v = (&v * &v) % &m - 2;
    }
    v.is_zero()
}

/// `is_mersenne_prime(n)`.
pub fn is_mersenne_prime(n: &BigInt) -> NResult<bool> {
    if *n < big(1) {
        return Ok(false);
    }
    if !(n & (n + 1u32)).is_zero() {
        return Ok(false);
    }
    let p = n.bits();
    if MERSENNE_PRIME_EXPONENTS.contains(&p) {
        return Ok(true);
    }
    if p < 65_000_000 || !isprime(&big(p as i64)) {
        return Ok(false);
    }
    if lucas_lehmer_primality_test(p) {
        return Err(format!(
            "This Mersenne Prime, 2^{p} - 1, should be added to SymPy's known values."
        ));
    }
    Ok(false)
}
