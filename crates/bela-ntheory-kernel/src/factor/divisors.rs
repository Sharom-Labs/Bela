//! Divisors: all, unitary and anti-divisors, their counts, `core` and the
//! divisor sums.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};

use super::factorint;
use crate::util::big;

/// Owned lazy divisors in SymPy's generator order (smallest prime varies fastest).
/// Construction does not factor or enumerate `n`; storage is proportional to its
/// distinct prime factors, not the number of divisors. Input is nonnegative.
#[derive(Clone, Debug)]
pub struct Divisors {
    n: BigInt,
    proper: bool,
    initialized: bool,
    done: bool,
    digits: Vec<(BigInt, u32, u32, BigInt)>,
    product: BigInt,
}
impl Divisors {
    pub fn new(n: BigInt, proper: bool) -> Self {
        Self {
            n,
            proper,
            initialized: false,
            done: false,
            digits: Vec::new(),
            product: BigInt::one(),
        }
    }
    /// Factor once, without yielding a divisor. This lets adapters defer a
    /// proper-flag truth conversion until after source-visible factor hooks.
    pub fn prepare(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        if self.n > BigInt::one() {
            let mut factors = factorint(&self.n);
            factors.sort_by(|a, b| a.0.cmp(&b.0));
            self.digits = factors
                .into_iter()
                .map(|(p, e)| (p, e, 0, BigInt::one()))
                .collect();
        }
    }
    /// Configure filtering before the first divisor is yielded.
    pub fn set_proper(&mut self, proper: bool) {
        self.proper = proper;
    }
    fn advance(&mut self) {
        for (prime, max, exponent, power) in &mut self.digits {
            if *exponent < *max {
                *exponent += 1;
                *power *= &*prime;
                self.product *= &*prime;
                return;
            }
            self.product /= &*power;
            *exponent = 0;
            *power = BigInt::one();
        }
        self.done = true;
    }
}
impl Iterator for Divisors {
    type Item = BigInt;
    fn next(&mut self) -> Option<BigInt> {
        if self.done {
            return None;
        }
        self.prepare();
        if self.n <= BigInt::one() {
            self.done = true;
            return (!self.proper && self.n.is_one()).then(BigInt::one);
        }
        loop {
            let value = self.product.clone();
            self.advance();
            if !self.proper || value != self.n {
                return Some(value);
            }
            if self.done {
                return None;
            }
        }
    }
}

/// The divisors of `n >= 0` in SymPy's generator order (`_divisors`);
/// `proper` leaves out `n`.
pub fn divisors_unsorted(n: &BigInt, proper: bool) -> Vec<BigInt> {
    Divisors::new(n.clone(), proper).collect()
}

/// `divisors(abs(n))`, ascending; `proper` leaves out `n`.
pub fn divisors(n: &BigInt, proper: bool) -> Vec<BigInt> {
    let mut ds = divisors_unsorted(&n.abs(), proper);
    ds.sort();
    ds
}

/// `divisor_count(n, modulus, proper)`.
pub fn divisor_count(n: &BigInt, modulus: &BigInt, proper: bool) -> BigInt {
    if modulus.is_zero() {
        return BigInt::zero();
    }
    let mut n = n.clone();
    if !modulus.is_one() {
        let (q, r) = n.div_mod_floor(modulus);
        if !r.is_zero() {
            return BigInt::zero();
        }
        n = q;
    }
    if n.is_zero() {
        return BigInt::zero();
    }
    let mut c = BigInt::one();
    for (p, e) in factorint(&n) {
        if p > BigInt::one() {
            c *= e + 1;
        }
    }
    if !c.is_zero() && proper {
        c -= 1;
    }
    c
}

/// The unitary divisors of `n >= 0` in SymPy's generator order.
pub fn udivisors(n: &BigInt) -> Vec<BigInt> {
    if *n <= BigInt::one() {
        return if n.is_one() {
            vec![BigInt::one()]
        } else {
            vec![]
        };
    }
    let pows: Vec<BigInt> = factorint(n)
        .into_iter()
        .map(|(p, e)| num_traits::pow(p, e as usize))
        .collect();
    (0..1u64 << pows.len())
        .map(|i| {
            let mut d = BigInt::one();
            for (k, pw) in pows.iter().enumerate() {
                if i >> k & 1 == 1 {
                    d *= pw;
                }
            }
            d
        })
        .collect()
}

/// `udivisor_count(n)`.
pub fn udivisor_count(n: &BigInt) -> BigInt {
    if n.is_zero() {
        return BigInt::zero();
    }
    let k = factorint(n)
        .iter()
        .filter(|(p, _)| *p > BigInt::one())
        .count();
    BigInt::one() << k
}

/// The anti-divisors of `n >= 0` in SymPy's generator order.
pub fn antidivisors(n: &BigInt) -> Vec<BigInt> {
    let mut out = vec![];
    if *n <= big(2) {
        return out;
    }
    for d in divisors_unsorted(n, false) {
        let y: BigInt = 2 * d;
        if *n > y && !(n % &y).is_zero() {
            out.push(y);
        }
    }
    for m in [2 * n - 1, 2 * n + 1] {
        for d in divisors_unsorted(&m, false) {
            if *n > d && d >= big(2) && !(n % &d).is_zero() {
                out.push(d);
            }
        }
    }
    out
}

/// `antidivisor_count(n)`.
pub fn antidivisor_count(n: &BigInt) -> BigInt {
    let n = n.abs();
    if n <= big(2) {
        return BigInt::zero();
    }
    let one = BigInt::one();
    divisor_count(&(2 * &n - 1), &one, false)
        + divisor_count(&(2 * &n + 1), &one, false)
        + divisor_count(&n, &one, false)
        - divisor_count(&n, &big(2), false)
        - 5
}

/// `core(n, t)`: the `t`-th power free part of `n`.
pub fn core(n: &BigInt, t: u64) -> BigInt {
    let mut y = BigInt::one();
    for (p, e) in factorint(n) {
        y *= num_traits::pow(p, (e as u64 % t) as usize);
    }
    y
}

/// `_divisor_sigma(n, k)`.
pub fn divisor_sigma_k(n: &BigInt, k: u64) -> BigInt {
    let mut s = BigInt::one();
    for (p, e) in factorint(n) {
        if k == 0 {
            s *= e + 1;
        } else {
            let pk = num_traits::pow(p.clone(), k as usize);
            let num = num_traits::pow(pk.clone(), e as usize + 1) - 1;
            s *= num / (pk - 1);
        }
    }
    s
}

/// `divisor_sigma(n, k)`: the sum of the `k`th powers of the divisors.
pub fn divisor_sigma(n: &BigInt, k: u32) -> BigInt {
    divisor_sigma_k(n, k as u64)
}

#[cfg(test)]
#[path = "divisors/lazy_tests.rs"]
mod lazy_tests;
