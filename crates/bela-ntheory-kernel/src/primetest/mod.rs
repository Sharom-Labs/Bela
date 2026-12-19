//! `sympy.ntheory.primetest`: Miller-Rabin, the Fermat and Euler
//! pseudoprime tests and `isprime` (deterministic Miller-Rabin bases below
//! `3.3 * 10**24`, strong BPSW above).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::NResult;
use crate::util::PowMod as _;
use crate::util::{WordModulus, big, bit_scan1, powmod64};

mod chain;
mod lucas;
pub use lucas::{
    MERSENNE_PRIME_EXPONENTS, is_extra_strong_lucas_prp, is_mersenne_prime, is_selfridge_prp,
    is_strong_selfridge_prp, lucas_extrastrong_params, lucas_lehmer_primality_test, lucas_sequence,
    proth_test,
};

/// `is_square(n)` for `n >= 0`.
pub fn is_square(n: &BigInt) -> bool {
    if n.is_negative() {
        return false;
    }
    let s = n.sqrt();
    &s * &s == *n
}

/// The strong probable-prime test to base `a` for odd `n > 2`
/// (`_is_strong_prp`).
pub fn is_strong_prp_raw(n: &BigInt, a: &BigInt) -> bool {
    if n.bits() > 64
        && n.is_positive()
        && n.is_odd()
        && let Some(a) = a.to_u64()
    {
        return chain::strong_prp_word(n.magnitude(), a);
    }
    let nm1: BigInt = n - 1;
    let s = bit_scan1(&nm1);
    let mut x = a.pow_mod(&(&nm1 >> s), n);
    if x.is_one() || x == nm1 {
        return true;
    }
    for _ in 1..s {
        x = (&x * &x) % n;
        if x == nm1 {
            return true;
        }
        if x.is_one() {
            return false;
        }
    }
    false
}

/// `mr(n, bases)`: Miller-Rabin with the given bases.
pub fn mr(n: &BigInt, bases: &[BigInt]) -> bool {
    if *n < big(2) || (*n > big(2) && n.is_even()) {
        return false;
    }
    // The public arbitrary-precision API should use the same machine-word
    // kernel as isprime when n fits. Keep BigInt reduction for oversized
    // bases and the original behavior of ignoring negative bases.
    if let Some(small_n) = n.to_u64() {
        for base in bases {
            let small_base = match base.to_u64() {
                Some(b) => b,
                None if base.is_negative() => continue,
                None => (base % n).to_u64().expect("nonnegative reduced base"),
            };
            if !mr_u64(small_n, &[small_base]) {
                return false;
            }
        }
        return true;
    }
    for base in bases {
        let b = if base >= n { base % n } else { base.clone() };
        if b >= big(2) && !is_strong_prp_raw(n, &b) {
            return false;
        }
    }
    true
}

fn mr_u64(n: u64, bases: &[u64]) -> bool {
    if n < 2 || (n > 2 && n % 2 == 0) {
        return false;
    }
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    let modulus = WordModulus::new(n);
    'bases: for &base in bases {
        let a = base % n;
        if a < 2 {
            continue;
        }
        let mut x = modulus.pow(a, d);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = modulus.mul(x, x);
            if x == n - 1 {
                continue 'bases;
            }
            if x == 1 {
                return false;
            }
        }
        return false;
    }
    true
}

/// `is_fermat_prp(n, a)` (gmpy).
pub fn is_fermat_prp(n: &BigInt, a: &BigInt) -> NResult<bool> {
    if *a < big(2) {
        return Err("is_fermat_prp() requires 'a' greater than or equal to 2".into());
    }
    if *n < big(1) {
        return Err("is_fermat_prp() requires 'n' be greater than 0".into());
    }
    if n.is_one() {
        return Ok(false);
    }
    if n.is_even() {
        return Ok(*n == big(2));
    }
    let a = a % n;
    if !n.gcd(&a).is_one() {
        return Err("is_fermat_prp() requires gcd(n,a) == 1".into());
    }
    Ok(a.pow_mod(&(n - 1), n).is_one())
}

/// `is_euler_prp(n, a)` (gmpy): the Euler-Jacobi test.
pub fn is_euler_prp(n: &BigInt, a: &BigInt) -> NResult<bool> {
    if *a < big(2) {
        return Err("is_euler_prp() requires 'a' greater than or equal to 2".into());
    }
    if *n < big(1) {
        return Err("is_euler_prp() requires 'n' be greater than 0".into());
    }
    if n.is_one() {
        return Ok(false);
    }
    if n.is_even() {
        return Ok(*n == big(2));
    }
    let a = a % n;
    if !n.gcd(&a).is_one() {
        return Err("is_euler_prp() requires gcd(n,a) == 1".into());
    }
    let j = BigInt::from(jacobi(&a, n)).mod_floor(n);
    Ok(a.pow_mod(&(n >> 1), n) == j)
}

/// `is_euler_pseudoprime(n, a)`.
pub fn is_euler_pseudoprime(n: &BigInt, a: &BigInt) -> NResult<bool> {
    if let (Some(n), Some(a)) = (n.to_u64(), a.to_u64()) {
        return is_euler_pseudoprime_u64(n, a);
    }
    if *a < big(1) {
        return Err("a should be an integer greater than 0".into());
    }
    if *n < big(1) {
        return Err("n should be an integer greater than 0".into());
    }
    if n.is_one() {
        return Ok(false);
    }
    if a.is_one() {
        return Ok(*n == big(2) || n.is_odd());
    }
    if n.is_even() {
        return Ok(*n == big(2));
    }
    if !n.gcd(a).is_one() {
        return Err("The two numbers should be relatively prime".into());
    }
    let x = a.pow_mod(&((n - 1) >> 1), n);
    Ok(x.is_one() || x == n - 1)
}

/// Allocation-free Euler pseudoprime test for machine-word inputs. Keep the
/// validation order and special cases of the arbitrary-precision entry point.
pub fn is_euler_pseudoprime_u64(n: u64, a: u64) -> NResult<bool> {
    if a == 0 {
        return Err("a should be an integer greater than 0".into());
    }
    if n == 0 {
        return Err("n should be an integer greater than 0".into());
    }
    if n == 1 {
        return Ok(false);
    }
    if a == 1 {
        return Ok(n == 2 || n & 1 != 0);
    }
    if n & 1 == 0 {
        return Ok(n == 2);
    }
    if n.gcd(&a) != 1 {
        return Err("The two numbers should be relatively prime".into());
    }
    let x = powmod64(a % n, (n - 1) >> 1, n);
    Ok(x == 1 || x == n - 1)
}

/// gmpy's `jacobi(x, y)` for odd positive `y`.
pub fn jacobi(x: &BigInt, y: &BigInt) -> i32 {
    let mut x = x.mod_floor(y);
    let mut y = y.clone();
    if x.is_zero() {
        return i32::from(y.is_one());
    }
    let mut j = 1;
    while !x.is_zero() {
        let tz = bit_scan1(&x);
        x >>= tz;
        let r = (&y % 8u32).to_u32().unwrap_or(0);
        if tz % 2 == 1 && (r == 3 || r == 5) {
            j = -j;
        }
        std::mem::swap(&mut x, &mut y);
        if (&x % 4u32).to_u32() == Some(3) && (&y % 4u32).to_u32() == Some(3) {
            j = -j;
        }
        x = x.mod_floor(&y);
    }
    if y.is_one() { j } else { 0 }
}

const MR_BASES_32: [u64; 256] = [
    15591, 2018, 166, 7429, 8064, 16045, 10503, 4399, 1949, 1295, 2776, 3620, 560, 3128, 5212,
    2657, 2300, 2021, 4652, 1471, 9336, 4018, 2398, 20462, 10277, 8028, 2213, 6219, 620, 3763,
    4852, 5012, 3185, 1333, 6227, 5298, 1074, 2391, 5113, 7061, 803, 1269, 3875, 422, 751, 580,
    4729, 10239, 746, 2951, 556, 2206, 3778, 481, 1522, 3476, 481, 2487, 3266, 5633, 488, 3373,
    6441, 3344, 17, 15105, 1490, 4154, 2036, 1882, 1813, 467, 3307, 14042, 6371, 658, 1005, 903,
    737, 1887, 7447, 1888, 2848, 1784, 7559, 3400, 951, 13969, 4304, 177, 41, 19875, 3110, 13221,
    8726, 571, 7043, 6943, 1199, 352, 6435, 165, 1169, 3315, 978, 233, 3003, 2562, 2994, 10587,
    10030, 2377, 1902, 5354, 4447, 1555, 263, 27027, 2283, 305, 669, 1912, 601, 6186, 429, 1930,
    14873, 1784, 1661, 524, 3577, 236, 2360, 6146, 2850, 55637, 1753, 4178, 8466, 222, 2579, 2743,
    2031, 2226, 2276, 374, 2132, 813, 23788, 1610, 4422, 5159, 1725, 3597, 3366, 14336, 579, 165,
    1375, 10018, 12616, 9816, 1371, 536, 1867, 10864, 857, 2206, 5788, 434, 8085, 17618, 727, 3639,
    1595, 4944, 2129, 2029, 8195, 8344, 6232, 9183, 8126, 1870, 3296, 7455, 8947, 25017, 541,
    19115, 368, 566, 5674, 411, 522, 1027, 8215, 2050, 6544, 10049, 614, 774, 2333, 3007, 35201,
    4706, 1152, 1785, 1028, 1540, 3743, 493, 4474, 2521, 26845, 8354, 864, 18915, 5465, 2447, 42,
    4511, 1660, 166, 1249, 6259, 2553, 304, 272, 7286, 73, 6554, 899, 2816, 5197, 13330, 7054,
    2818, 3199, 811, 922, 350, 7514, 4452, 3449, 2663, 4708, 418, 1621, 1171, 3471, 88, 11345, 412,
    1559, 194,
];

/// `isprime(n)` for a machine integer.
pub fn isprime_u64(n: u64) -> bool {
    if n == 2 || n == 3 || n == 5 {
        return true;
    }
    if n < 2 || n % 2 == 0 || n % 3 == 0 || n % 5 == 0 {
        return false;
    }
    if n < 49 {
        return true;
    }
    for p in [7u64, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47] {
        if n % p == 0 {
            return false;
        }
    }
    if n < 2809 {
        return true;
    }
    if n < 65077 {
        let x = powmod64(2, n >> 1, n);
        return (x == 1 || x == n - 1) && ![8321, 31621, 42799, 49141, 49981].contains(&n);
    }
    if n < 341531 {
        return mr_u64(n, &[9345883071009581737]);
    }
    if n < 4296595241 {
        let mut h = ((n >> 16) ^ n).wrapping_mul(73244475);
        h = ((h >> 16) ^ h).wrapping_mul(73244475);
        h = ((h >> 16) ^ h) & 255;
        return mr_u64(n, &[MR_BASES_32[h as usize]]);
    }
    if n < 350269456337 {
        return mr_u64(
            n,
            &[
                4230279247111683200,
                14694767155120705706,
                16641139526367750375,
            ],
        );
    }
    if n < 55245642489451 {
        return mr_u64(
            n,
            &[
                2,
                141889084524735,
                1199124725622454117,
                11096072698276303650,
            ],
        );
    }
    if n < 7999252175582851 {
        return mr_u64(
            n,
            &[
                2,
                4130806001517,
                149795463772692060,
                186635894390467037,
                3967304179347715805,
            ],
        );
    }
    if n < 585226005592931977 {
        return mr_u64(
            n,
            &[
                2,
                123635709730000,
                9233062284813009,
                43835965440333360,
                761179012939631437,
                1263739024124850375,
            ],
        );
    }
    mr_u64(n, &[2, 325, 9375, 28178, 450775, 9780504, 1795265022])
}

/// `isprime(n)`.
pub fn isprime(n: &BigInt) -> bool {
    if n.is_negative() {
        return false;
    }
    if let Some(m) = n.to_u64() {
        return isprime_u64(m);
    }
    for p in [2u32, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47] {
        if (n % p).is_zero() {
            return false;
        }
    }
    let small: Vec<BigInt> = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41]
        .iter()
        .map(|&p| big(p))
        .collect();
    let b1: BigInt = "318665857834031151167461".parse().expect("constant");
    if *n < b1 {
        return mr(n, &small[..12]);
    }
    let b2: BigInt = "3317044064679887385961981".parse().expect("constant");
    if *n < b2 {
        return mr(n, &small);
    }
    is_strong_bpsw_prp(n)
}

/// `is_strong_bpsw_prp(n)` for odd `n > 1`.
pub fn is_strong_bpsw_prp(n: &BigInt) -> bool {
    if n.is_one() {
        return false;
    }
    if n.is_even() {
        return *n == big(2);
    }
    is_strong_prp_raw(n, &big(2)) && lucas::strong_selfridge_raw(n).unwrap_or(false)
}

/// `is_gaussian_prime(a + b*I)` for integer parts.
pub fn is_gaussian_prime(a: &BigInt, b: &BigInt) -> bool {
    if a.is_zero() {
        let b = b.abs();
        return isprime(&b) && (&b % 4u32).to_u32() == Some(3);
    }
    if b.is_zero() {
        let a = a.abs();
        return isprime(&a) && (&a % 4u32).to_u32() == Some(3);
    }
    isprime(&(a * a + b * b))
}

#[cfg(test)]
mod mr_dispatch_tests;

#[cfg(test)]
mod euler_word_tests;
