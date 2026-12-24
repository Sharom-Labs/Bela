//! Number classes and digit functions of `factor_`: perfect, abundant,
//! deficient and amicable numbers, smoothness, `multiplicity_in_factorial`
//! and the digital root (`dra`) and multiplicative digital root (`drm`).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};

use super::factorint;
use crate::NResult;
use crate::primetest::{MERSENNE_PRIME_EXPONENTS, is_mersenne_prime};
use crate::util::big;

/// `smoothness(n)`: `(largest prime factor, largest prime power factor)`.
pub fn smoothness(n: &BigInt) -> (BigInt, BigInt) {
    if n.is_one() {
        return (BigInt::one(), BigInt::one());
    }
    let fs = factorint(n);
    let p = fs.iter().map(|(p, _)| p.clone()).max().unwrap_or_default();
    let pp = fs
        .iter()
        .map(|(p, e)| num_traits::pow(p.clone(), *e as usize))
        .max()
        .unwrap_or_default();
    (p, pp)
}

/// `multiplicity_in_factorial(p, n)`: the largest `m` with `p**m | n!`.
pub fn multiplicity_in_factorial(p: &BigInt, n: &BigInt) -> NResult<BigInt> {
    if !p.is_positive() {
        return Err(format!("expecting positive integer got {p}"));
    }
    if n.is_negative() {
        return Err(format!("expecting non-negative integer got {n}"));
    }
    // For each exponent v keep the largest prime with that exponent.
    let mut f: Vec<(u64, BigInt)> = vec![];
    for (k, v) in factorint(p) {
        let v = v as u64;
        match f.iter_mut().find(|e| e.0 == v) {
            Some(e) => {
                if k > e.1 {
                    e.1 = k;
                }
            }
            None => f.push((v, k)),
        }
    }
    let mut best: Option<BigInt> = None;
    for (v, k) in f {
        let s: BigInt = crate::digits(n, &k).into_iter().skip(1).sum();
        let m = (n - s) / (&k - 1u32) / v;
        best = Some(match best {
            Some(b) if b <= m => b,
            _ => m,
        });
    }
    // `min(...)` over the factors of `p = 1`: none
    best.ok_or_else(|| "min() iterable argument is empty".to_string())
}

/// `abundance(n) = sigma(n) - 2*n`.
pub fn abundance(n: &BigInt) -> BigInt {
    super::divisor_sigma_k(n, 1) - 2 * n
}

/// `is_perfect(n)`.
pub fn is_perfect(n: &BigInt) -> NResult<bool> {
    if *n < big(1) {
        return Ok(false);
    }
    if n.is_even() {
        let m = (n.bits() + 1) >> 1;
        let v: BigInt = (BigInt::one() << (m - 1)) * ((BigInt::one() << m) - 1);
        if v != *n {
            return Ok(false);
        }
        return Ok(MERSENNE_PRIME_EXPONENTS.contains(&m)
            || is_mersenne_prime(&((BigInt::one() << m) - 1))?);
    }
    if n.bits() < 6644 && *n < num_traits::pow(big(10), 2000) {
        return Ok(false);
    }
    if (n % 105u32).is_zero() {
        return Ok(false);
    }
    if [(12u32, 1u32), (468, 117), (324, 81)]
        .iter()
        .all(|&(m, r)| n % m != BigInt::from(r))
    {
        return Ok(false);
    }
    let result = abundance(n).is_zero();
    if result {
        return Err("odd perfect number found".into());
    }
    Ok(result)
}

/// `is_abundant(n)`.
pub fn is_abundant(n: &BigInt) -> NResult<bool> {
    if is_perfect(n)? {
        return Ok(false);
    }
    Ok((n % 6u32).is_zero() || abundance(n).is_positive())
}

/// `is_deficient(n)`.
pub fn is_deficient(n: &BigInt) -> NResult<bool> {
    if is_perfect(n)? {
        return Ok(false);
    }
    Ok(abundance(n).is_negative())
}

/// `is_amicable(m, n)`.
pub fn is_amicable(m: &BigInt, n: &BigInt) -> bool {
    let s = m + n;
    m != n && s == super::divisor_sigma_k(m, 1) && s == super::divisor_sigma_k(n, 1)
}

/// `dra(n, b)`: the digital root of `n` in base `b`.
pub fn dra(n: &BigInt, b: &BigInt) -> NResult<BigInt> {
    let num = n.abs();
    if *b <= BigInt::one() {
        return Err("Base should be an integer greater than 1".into());
    }
    if num.is_zero() {
        return Ok(BigInt::zero());
    }
    Ok((num - 1u32).mod_floor(&(b - 1u32)) + 1u32)
}

/// `drm(n, b)`: the multiplicative digital root of `n` in base `b`.
pub fn drm(n: &BigInt, b: &BigInt) -> NResult<BigInt> {
    let mut n = n.abs();
    if *b <= BigInt::one() {
        return Err("Base should be an integer greater than 1".into());
    }
    while n >= *b {
        let mut mul = BigInt::one();
        while n > BigInt::one() {
            let (q, r) = n.div_rem(b);
            n = q;
            if r.is_zero() {
                return Ok(BigInt::zero());
            }
            mul *= r;
        }
        n = mul;
    }
    Ok(n)
}
