//! The prime fields sparse lifting works in, and its private random numbers.
//!
//! Lifting is done modulo `P = max(p, 2**61 - 1)` (as in the reference
//! implementation): sparse interpolation fails with probability
//! proportional to `1/P`, so a small prime chosen from the Mignotte bound
//! is replaced by the Mersenne prime `2**61 - 1`, whose residues fit a
//! machine word. When the Mignotte bound itself exceeds that, lifting works
//! modulo Wang's prime `p` with big integers.

use std::cell::Cell;
use std::fmt::Debug;
use std::hash::Hash;

use num_bigint::{BigInt, Sign};
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

/// A deterministic SplitMix64 generator. Lifting never touches Wang's
/// evaluation-point generator, and its random choices affect only the
/// running time, never the factors.
pub(super) struct Rng(Cell<u64>);

impl Rng {
    pub(super) fn new(seed: u64) -> Rng {
        Rng(Cell::new(seed))
    }

    pub(super) fn next_u64(&self) -> u64 {
        let s = self.0.get().wrapping_add(0x9e37_79b9_7f4a_7c15);
        self.0.set(s);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// Arithmetic in `Z_P` for a prime `P`.
pub(super) trait Field {
    type E: Clone + Eq + Hash + Debug;

    fn zero(&self) -> Self::E;
    fn one(&self) -> Self::E;
    fn is_zero(&self, a: &Self::E) -> bool;
    fn add(&self, a: &Self::E, b: &Self::E) -> Self::E;
    fn sub(&self, a: &Self::E, b: &Self::E) -> Self::E;
    fn mul(&self, a: &Self::E, b: &Self::E) -> Self::E;
    fn neg(&self, a: &Self::E) -> Self::E;
    /// The inverse of a nonzero element.
    fn inv(&self, a: &Self::E) -> Self::E;
    /// The residue of an integer.
    fn elem(&self, a: &BigInt) -> Self::E;
    /// The representative in `(-P/2, P/2]`.
    fn to_symmetric(&self, a: &Self::E) -> BigInt;
    /// The representative in `[0, P)`.
    fn to_int(&self, a: &Self::E) -> BigInt;
    fn modulus(&self) -> BigInt;
    /// A uniformly random nonzero element.
    fn random_nonzero(&self, rng: &Rng) -> Self::E;

    fn pow(&self, a: &Self::E, mut e: u64) -> Self::E {
        let (mut r, mut b) = (self.one(), a.clone());
        while e > 0 {
            if e & 1 == 1 {
                r = self.mul(&r, &b);
            }
            b = self.mul(&b, &b);
            e >>= 1;
        }
        r
    }

    /// `a + b*c`.
    fn mul_add(&self, a: &Self::E, b: &Self::E, c: &Self::E) -> Self::E {
        self.add(a, &self.mul(b, c))
    }
}

/// `Z_P` for the Mersenne prime `P = 2**61 - 1`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mersenne61;

pub(super) const M61: u64 = (1 << 61) - 1;

#[inline]
fn reduce128(x: u128) -> u64 {
    // x < 2**122, so x = hi*2**61 + lo with hi, lo < 2**61 and 2**61 = 1.
    let s = (x as u64 & M61) + (x >> 61) as u64;
    let s = (s & M61) + (s >> 61);
    if s >= M61 { s - M61 } else { s }
}

impl Field for Mersenne61 {
    type E = u64;

    fn zero(&self) -> u64 {
        0
    }
    fn one(&self) -> u64 {
        1
    }
    fn is_zero(&self, a: &u64) -> bool {
        *a == 0
    }
    #[inline]
    fn add(&self, a: &u64, b: &u64) -> u64 {
        let s = a + b;
        if s >= M61 { s - M61 } else { s }
    }
    #[inline]
    fn sub(&self, a: &u64, b: &u64) -> u64 {
        if a >= b { a - b } else { a + M61 - b }
    }
    #[inline]
    fn mul(&self, a: &u64, b: &u64) -> u64 {
        reduce128(*a as u128 * *b as u128)
    }
    fn neg(&self, a: &u64) -> u64 {
        if *a == 0 { 0 } else { M61 - a }
    }
    fn inv(&self, a: &u64) -> u64 {
        self.pow(a, M61 - 2)
    }
    fn elem(&self, a: &BigInt) -> u64 {
        a.mod_floor(&BigInt::from(M61)).to_u64().expect("reduced")
    }
    fn to_symmetric(&self, a: &u64) -> BigInt {
        if *a > M61 / 2 {
            BigInt::from(*a) - BigInt::from(M61)
        } else {
            BigInt::from(*a)
        }
    }
    fn to_int(&self, a: &u64) -> BigInt {
        BigInt::from(*a)
    }
    fn modulus(&self) -> BigInt {
        BigInt::from(M61)
    }
    fn random_nonzero(&self, rng: &Rng) -> u64 {
        1 + rng.next_u64() % (M61 - 1)
    }
    #[inline]
    fn mul_add(&self, a: &u64, b: &u64, c: &u64) -> u64 {
        reduce128(*a as u128 + *b as u128 * *c as u128)
    }
}

/// `Z_P` for a prime `P` above `2**61`, with big integers.
#[derive(Clone, Debug)]
pub(super) struct BigPrime {
    p: BigInt,
    half: BigInt,
}

impl BigPrime {
    pub(super) fn new(p: BigInt) -> BigPrime {
        let half = &p >> 1;
        BigPrime { p, half }
    }
}

impl Field for BigPrime {
    type E = BigInt;

    fn zero(&self) -> BigInt {
        BigInt::zero()
    }
    fn one(&self) -> BigInt {
        BigInt::one()
    }
    fn is_zero(&self, a: &BigInt) -> bool {
        a.is_zero()
    }
    fn add(&self, a: &BigInt, b: &BigInt) -> BigInt {
        let s = a + b;
        if s >= self.p { s - &self.p } else { s }
    }
    fn sub(&self, a: &BigInt, b: &BigInt) -> BigInt {
        let s = a - b;
        if s.sign() == Sign::Minus {
            s + &self.p
        } else {
            s
        }
    }
    fn mul(&self, a: &BigInt, b: &BigInt) -> BigInt {
        (a * b) % &self.p
    }
    fn neg(&self, a: &BigInt) -> BigInt {
        if a.is_zero() {
            BigInt::zero()
        } else {
            &self.p - a
        }
    }
    fn inv(&self, a: &BigInt) -> BigInt {
        a.modpow(&(&self.p - 2u32), &self.p)
    }
    fn elem(&self, a: &BigInt) -> BigInt {
        a.mod_floor(&self.p)
    }
    fn to_symmetric(&self, a: &BigInt) -> BigInt {
        if *a > self.half {
            a - &self.p
        } else {
            a.clone()
        }
    }
    fn to_int(&self, a: &BigInt) -> BigInt {
        a.clone()
    }
    fn modulus(&self) -> BigInt {
        self.p.clone()
    }
    fn random_nonzero(&self, rng: &Rng) -> BigInt {
        let words = self.p.bits().div_ceil(64) as usize + 1;
        let mut x = BigInt::zero();
        for _ in 0..words {
            x = (x << 64) + rng.next_u64();
        }
        x.mod_floor(&(&self.p - 1u32)) + 1u32
    }
    fn pow(&self, a: &BigInt, e: u64) -> BigInt {
        a.modpow(&BigInt::from(e), &self.p)
    }
}
