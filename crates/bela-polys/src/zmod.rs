//! Word-size modular arithmetic for multimodular algorithms: 31-bit primes
//! (so products fit a `u64`), residues of big integers, incremental
//! Chinese remaindering and rational reconstruction.
//!
//! These back fast paths whose results are unique (a resultant, a reduced
//! row echelon form), so they agree with SymPy's direct algorithms.

use num_bigint::{BigInt, Sign};
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::primes::isprime_u64;

/// The primes below `2**31`, descending: the same sequence every time.
pub struct Primes {
    next: u64,
}

impl Default for Primes {
    fn default() -> Self {
        Self::new()
    }
}

impl Primes {
    pub fn new() -> Primes {
        Primes { next: 1 << 31 }
    }
}

impl Iterator for Primes {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        loop {
            self.next -= 1;
            if self.next < 1 << 20 {
                return None;
            }
            if isprime_u64(self.next) {
                return Some(self.next);
            }
        }
    }
}

#[inline]
pub fn mul(a: u64, b: u64, p: u64) -> u64 {
    a * b % p
}

#[inline]
pub fn sub(a: u64, b: u64, p: u64) -> u64 {
    if a >= b { a - b } else { a + p - b }
}

#[inline]
pub fn add(a: u64, b: u64, p: u64) -> u64 {
    let s = a + b;
    if s >= p { s - p } else { s }
}

pub fn pow(mut a: u64, mut e: u64, p: u64) -> u64 {
    let mut r = 1 % p;
    while e > 0 {
        if e & 1 == 1 {
            r = mul(r, a, p);
        }
        a = mul(a, a, p);
        e >>= 1;
    }
    r
}

/// The inverse of a nonzero residue modulo the prime `p`.
pub fn inv(a: u64, p: u64) -> u64 {
    pow(a, p - 2, p)
}

/// `n mod p` in `[0, p)`.
pub fn residue(n: &BigInt, p: u64) -> u64 {
    let r = n.mod_floor(&BigInt::from(p));
    r.to_u64().expect("a residue")
}

/// Values known modulo a growing product of primes.
pub struct Crt {
    pub modulus: BigInt,
    pub values: Vec<BigInt>,
}

impl Default for Crt {
    fn default() -> Self {
        Self::new()
    }
}

impl Crt {
    pub fn new() -> Crt {
        Crt {
            modulus: BigInt::one(),
            values: vec![],
        }
    }

    /// Combine with the images `r` modulo the prime `p` (coprime to the
    /// modulus so far).
    pub fn add_image(&mut self, r: &[u64], p: u64) {
        if self.values.is_empty() && self.modulus.is_one() {
            self.values = r.iter().map(|&x| BigInt::from(x)).collect();
            self.modulus = BigInt::from(p);
            return;
        }
        let minv = inv(residue(&self.modulus, p), p);
        for (v, &ri) in self.values.iter_mut().zip(r) {
            let t = mul(sub(ri, residue(v, p), p), minv, p);
            if t != 0 {
                *v += &self.modulus * t;
            }
        }
        self.modulus *= p;
    }
}

/// The symmetric representative of `x` modulo `m`, in `(-m/2, m/2]`.
pub fn symmetric(x: &BigInt, m: &BigInt) -> BigInt {
    let r = x.mod_floor(m);
    if &r * 2 > *m { r - m } else { r }
}

/// `a/b` with `a = b*x` modulo `m` and `|a|, b < sqrt(m/2)`, or `None`.
pub fn ratrecon(x: &BigInt, m: &BigInt) -> Option<BigRational> {
    ratrecon_while(x, m, || true)
}

/// [`ratrecon`], or `None` once `go_on` is false.
pub(crate) fn ratrecon_while(
    x: &BigInt,
    m: &BigInt,
    mut go_on: impl FnMut() -> bool,
) -> Option<BigRational> {
    let x = x.mod_floor(m);
    if x.is_zero() {
        return Some(BigRational::zero());
    }
    // The least v with 2*v**2 >= m: a square at each step would take most of the time.
    let bound: BigInt = ((m + 1u32) / 2u32 - 1u32).sqrt() + 1u32;
    let at_least_bound = |v: &BigInt| *v >= bound;
    let (mut r0, mut s0) = (m.clone(), BigInt::zero());
    let (mut r1, mut s1) = (x, BigInt::one());
    while at_least_bound(&r1) {
        if !go_on() {
            return None;
        }
        let q = r0.div_floor(&r1);
        let r2 = &r0 - &q * &r1;
        let s2 = &s0 - &q * &s1;
        (r0, r1) = (r1, r2);
        (s0, s1) = (s1, s2);
    }
    if s1.is_zero() || at_least_bound(&s1.abs()) {
        return None;
    }
    let (a, b) = if s1.sign() == Sign::Minus {
        (-r1, -s1)
    } else {
        (r1, s1)
    };
    if a.gcd(&b) != BigInt::one() {
        return None;
    }
    Some(BigRational::new_raw(a, b))
}

#[cfg(test)]
#[path = "zmod/tests.rs"]
mod tests;
