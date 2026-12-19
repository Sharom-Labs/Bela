//! Integer helpers shared by the ntheory modules: the `sympy.external.gmpy`
//! primitives (`remove`, `iroot`, `invert`, `bit_scan1`, `sqrtrem`) and
//! machine-word modular arithmetic.

mod modring;
mod montgomery;
mod wordmod;
pub(crate) use modring::ModRing;
pub use montgomery::{PowMod, modpow_bigint, modpow_biguint};
pub(crate) use wordmod::{WordModulus, WordMultiplier};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

/// `n` as a `BigInt`.
pub fn big(n: i64) -> BigInt {
    BigInt::from(n)
}

/// `remove(x, f)`: `(x / f**m, m)` with `m` as large as possible. Powers
/// of two come from the low bits; other factors are divided out by repeated
/// squaring (f, f^2, f^4, ...), so a large multiplicity costs O(log m)
/// divisions instead of m.
pub fn remove(x: &BigInt, f: &BigInt) -> (BigInt, u64) {
    if x.is_zero() || f.abs() < big(2) {
        return (x.clone(), 0);
    }
    if *f == big(2) {
        let m = x.trailing_zeros().unwrap_or(0);
        return (x >> m, m);
    }
    if !(x % f).is_zero() {
        return (x.clone(), 0);
    }
    // pows[k] = f^(2^k), while it still divides x
    let mut pows = vec![f.clone()];
    let mut x = x.clone();
    loop {
        let next = pows.last().unwrap() * pows.last().unwrap();
        if next.bits() > x.bits() || !(&x % &next).is_zero() {
            break;
        }
        pows.push(next);
    }
    let mut m = 0u64;
    for (k, p) in pows.iter().enumerate().rev() {
        let (q, r) = x.div_rem(p);
        if r.is_zero() {
            x = q;
            m += 1 << k;
        }
    }
    // the descent takes each power at most once; finish any remainder
    loop {
        let (q, r) = x.div_rem(f);
        if !r.is_zero() {
            return (x, m);
        }
        x = q;
        m += 1;
    }
}

/// `iroot(y, n)`: `(floor(y**(1/n)), exact)` for `y >= 0`, `n >= 1`.
pub fn iroot(y: &BigInt, n: u32) -> (BigInt, bool) {
    if n == 1 {
        return (y.clone(), true);
    }
    if n > 0 && y.is_positive() {
        let bits = y.bits();
        if u64::from(n) >= bits {
            return (BigInt::one(), y.is_one());
        }
        // General Newton iteration forms large powers and divisions even
        // when a very high-degree root fits in a small word. An estimate
        // plus exact compensation avoids those divisions entirely.
        if bits > 1024 && n >= 32 {
            let lg = log2(y) / f64::from(n);
            if bits.div_ceil(u64::from(n)) <= 32 {
                let guess = (lg.exp2() + 0.5) as u64;
                return iroot_small_base(y, n, guess.max(1));
            }
            // Scaling the input into f64 range leaves only ~1024/n bits
            // in the root estimate, sometimes just a few. Preserve the
            // root's significand instead, avoiding long Newton transients.
            let shift = (lg as u64).saturating_sub(52);
            let mut root = BigInt::from((lg - shift as f64).exp2() as u64) << shift;
            // A seed below the root must not trigger early termination.
            // One integer Newton step is >= floor(root) by AM-GM; from
            // there the sequence decreases to the exact floor.
            root = (&root * (n - 1) + y / root.pow(n - 1)) / n;
            loop {
                let power = root.pow(n - 1);
                let next = (&root * (n - 1) + y / &power) / n;
                if next >= root {
                    let exact = &root * power == *y;
                    return (root, exact);
                }
                root = next;
            }
        }
    }
    let r = y.nth_root(n);
    let exact = num_traits::pow(r.clone(), n as usize) == *y;
    (r, exact)
}

fn iroot_small_base(y: &BigInt, n: u32, mut root: u64) -> (BigInt, bool) {
    let power = |base: u64| {
        if base.is_power_of_two() {
            BigInt::one() << (u64::from(base.trailing_zeros()) * u64::from(n))
        } else {
            BigInt::from(base).pow(n)
        }
    };
    // The floating estimate is only a starting point, never an exactness
    // test or a rejection criterion. Both directions retain exact bounds.
    let mut value = power(root);
    if value > *y {
        while value > *y {
            root -= 1;
            value = power(root);
        }
        return (BigInt::from(root), value == *y);
    }
    while value < *y {
        let next = power(root + 1);
        if next > *y {
            return (BigInt::from(root), false);
        }
        root += 1;
        value = next;
    }
    (BigInt::from(root), true)
}

/// `isqrt(n)` for `n >= 0`.
pub fn isqrt(n: &BigInt) -> BigInt {
    n.sqrt()
}

/// `sqrtrem(n)`: `(s, n - s**2)` with `s = isqrt(n)`.
pub fn sqrtrem(n: &BigInt) -> (BigInt, BigInt) {
    let s = n.sqrt();
    let r = n - &s * &s;
    (s, r)
}

/// `bit_scan1(n)`: the index of the lowest set bit (`n != 0`).
pub fn bit_scan1(n: &BigInt) -> u64 {
    n.trailing_zeros().unwrap_or(0)
}

/// `invert(a, m)`: the inverse of `a` modulo `m`, or None.
pub fn invert(a: &BigInt, m: &BigInt) -> Option<BigInt> {
    let m = m.abs();
    if m.is_one() {
        return Some(BigInt::zero());
    }
    let e = a.mod_floor(&m).extended_gcd(&m);
    if !e.gcd.is_one() {
        return None;
    }
    Some(e.x.mod_floor(&m))
}

/// Exact nonnegative-exponent modular power, with allocation-free word
/// arithmetic when the modulus and exponent fit. Preserve BigInt's behavior
/// for larger operands, negative moduli/exponents, and zero modulus.
pub(crate) fn modpow(b: &BigInt, e: &BigInt, m: &BigInt) -> BigInt {
    if let (Some(modulus), Some(exponent)) = (m.to_u64().filter(|&v| v != 0), e.to_u64()) {
        if exponent == 0 {
            return BigInt::from(1 % modulus);
        }
        let base = b
            .to_u64()
            .unwrap_or_else(|| b.mod_floor(m).to_u64().unwrap());
        return BigInt::from(WordModulus::new(modulus).pow(base, exponent));
    }
    modpow_bigint(b, e, m)
}

/// `pow(b, e, m)` with a possibly negative exponent (an inverse power).
pub fn pow_mod(b: &BigInt, e: &BigInt, m: &BigInt) -> Option<BigInt> {
    if m.is_one() {
        return Some(BigInt::zero());
    }
    if e.is_negative() {
        let inv = invert(b, m)?;
        return Some(modpow(&inv, &-e, m));
    }
    // `modpow` already reduces the base, including negative bases. Avoid
    // materializing a separate BigInt remainder for positive moduli.
    if m.is_positive() {
        Some(modpow(b, e, m))
    } else {
        Some(modpow(&b.mod_floor(m), e, m))
    }
}

/// The base-2 logarithm of a positive integer, as a float.
pub fn log2(n: &BigInt) -> f64 {
    let bits = n.bits();
    if bits <= 1000 {
        return n.to_f64().unwrap_or(f64::INFINITY).log2();
    }
    let shift = bits - 64;
    let top: BigInt = n >> shift;
    top.to_f64().unwrap_or(0.0).log2() + shift as f64
}

/// Python's `math.log(n)` for a positive integer `n`: the float `n` when
/// it fits, else `log(m) + e*log(2)` with `n ~ m * 2**e`.
pub fn ln(n: &BigInt) -> f64 {
    let bits = n.bits();
    if bits <= 1023 {
        return n.to_f64().unwrap_or(f64::INFINITY).ln();
    }
    // _PyLong_Frexp: n = m * 2**e with 0.5 <= m < 1, m rounded to 53 bits.
    let shift = bits - 55;
    let top: BigInt = n >> shift;
    let m = top.to_f64().unwrap_or(0.0) / 2f64.powi(55);
    m.ln() + std::f64::consts::LN_2 * bits as f64
}

/// Modular exponentiation on machine words; also used by the standalone BBP routine.
#[doc(hidden)]
#[inline]
pub fn powmod64(b: u64, e: u64, n: u64) -> u64 {
    WordModulus::new(n).pow(b, e)
}

/// gmpy's `gcdext(a, b)`: `(g, x, y)` with `x*a + y*b = g >= 0`, by the
/// plain extended Euclidean algorithm on `|a|`, `|b|`.
pub fn gcdext(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    if a.is_zero() || b.is_zero() {
        let g = if a.is_zero() { b.abs() } else { a.abs() };
        if g.is_zero() {
            return (BigInt::zero(), BigInt::zero(), BigInt::zero());
        }
        return (g.clone(), a.div_floor(&g), b.div_floor(&g));
    }
    let xs = if a.is_negative() { -1 } else { 1 };
    let ys = if b.is_negative() { -1 } else { 1 };
    let (mut a, mut b) = (a.abs(), b.abs());
    let (mut x, mut r) = (BigInt::one(), BigInt::zero());
    let (mut y, mut s) = (BigInt::zero(), BigInt::one());
    while !b.is_zero() {
        let (q, c) = a.div_mod_floor(&b);
        a = std::mem::replace(&mut b, c);
        let nr = &x - &q * &r;
        x = std::mem::replace(&mut r, nr);
        let ns = &y - &q * &s;
        y = std::mem::replace(&mut s, ns);
    }
    (a, x * xs, y * ys)
}

/// `math.prod(xs)`.
pub fn prod<'a>(xs: impl IntoIterator<Item = &'a BigInt>) -> BigInt {
    let mut p = BigInt::one();
    for x in xs {
        p *= x;
    }
    p
}

/// SymPy's `igcdex(a, b)`: `(x, y, g)` with `x*a + y*b == g == gcd(a, b)`.
pub fn igcdex(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let (g, x, y) = gcdext(a, b);
    (x, y, g)
}

/// SymPy's `integer_log(n, b)`: `(e, exact)` with `b**e <= |n| < b**(e + 1)`
/// and `exact` whether `n == b**e` (negative `n` and `b` as SymPy treats
/// them).
pub fn integer_log(n: &BigInt, b: &BigInt) -> crate::NResult<(u64, bool)> {
    if b.is_negative() {
        let (e, t) = integer_log(&n.abs(), &-b)?;
        return Ok((e, t && (e % 2 == 1) == n.is_negative()));
    }
    if *b <= BigInt::one() {
        return Err("base must be 2 or more".into());
    }
    if n.is_negative() {
        if *b != big(2) {
            return Ok((0, false));
        }
        return Ok((integer_log(&-n, b)?.0, false));
    }
    if n.is_zero() {
        return Err("n cannot be 0".into());
    }
    if n < b {
        return Ok((0, n.is_one()));
    }
    // A float estimate, corrected to the exact floor.
    let mut e = (log2(n) / log2(b)).floor().max(0.0) as u64;
    let mut p = num_traits::pow(b.clone(), e as usize);
    while &p > n {
        e -= 1;
        p /= b;
    }
    loop {
        let q = &p * b;
        if &q > n {
            break;
        }
        p = q;
        e += 1;
    }
    Ok((e, &p == n))
}

/// SymPy's `remove(n, p)` count, also used by integer multiplicity.
/// A factor must exceed one, even when `n` is zero.
pub fn remove_count(n: &BigInt, p: &BigInt) -> crate::NResult<u64> {
    if p <= &BigInt::one() {
        return Err("factor must be > 1".into());
    }
    if n.is_zero() {
        return Ok(0);
    }
    Ok(remove(&n.abs(), p).1)
}

#[cfg(test)]
#[path = "util/power_tests.rs"]
mod power_tests;

#[cfg(test)]
#[path = "util/high_degree_root_tests.rs"]
mod high_degree_root_tests;
