//! Allocation-free coordinate arithmetic: ordinary one-limb residues and
//! two-limb Montgomery residues. The latter retains a fifth temporary word
//! for carries above bit 255 with moduli near 2^128.
use num_bigint::{BigInt, BigUint};
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _};

use super::Arithmetic;

/// Ordinary word residues avoid Montgomery setup for single-limb moduli.
pub(super) struct NativeRing {
    n: u64,
    modulus_big: BigInt,
    reducer: crate::util::WordModulus,
}

impl NativeRing {
    pub(super) fn new(n: u64) -> Self {
        Self {
            n,
            modulus_big: BigInt::from(n),
            reducer: crate::util::WordModulus::new(n),
        }
    }
}

impl Arithmetic for NativeRing {
    type Value = u64;
    fn encode(&self, x: &BigInt) -> u64 {
        x.mod_floor(&self.modulus_big).to_u64().unwrap()
    }
    fn decode(&self, x: u64) -> BigInt {
        BigInt::from(x)
    }
    #[inline]
    fn mul(&self, a: &u64, b: &u64) -> u64 {
        self.reducer.mul(*a, *b)
    }
    #[inline]
    fn add(&self, a: &u64, b: &u64) -> u64 {
        let (sum, carry) = a.overflowing_add(*b);
        if carry || sum >= self.n {
            sum.wrapping_sub(self.n)
        } else {
            sum
        }
    }
    #[inline]
    fn sub(&self, a: &u64, b: &u64) -> u64 {
        if a >= b { a - b } else { self.n - (b - a) }
    }
}

pub(super) struct WordRing {
    modulus: u128,
    modulus_big: BigInt,
    negative_inverse: u64,
    r2: u128,
}

impl WordRing {
    pub(super) fn new(modulus: u128) -> Self {
        assert!(modulus > 1 && modulus & 1 == 1);
        let mut inverse = 1_u64;
        for _ in 0..6 {
            inverse =
                inverse.wrapping_mul(2_u64.wrapping_sub((modulus as u64).wrapping_mul(inverse)));
        }
        Self {
            modulus,
            modulus_big: BigInt::from(modulus),
            negative_inverse: inverse.wrapping_neg(),
            r2: ((BigUint::one() << 256_usize) % BigUint::from(modulus))
                .to_u128()
                .unwrap(),
        }
    }
}

impl Arithmetic for WordRing {
    type Value = u128;

    fn encode(&self, x: &BigInt) -> u128 {
        self.mul(&x.mod_floor(&self.modulus_big).to_u128().unwrap(), &self.r2)
    }

    fn decode(&self, x: u128) -> BigInt {
        BigInt::from(self.mul(&x, &1))
    }

    #[inline]
    fn mul(&self, a: &u128, b: &u128) -> u128 {
        let a = [*a as u64, (*a >> 64) as u64];
        let b = [*b as u64, (*b >> 64) as u64];
        let n = [self.modulus as u64, (self.modulus >> 64) as u64];
        let mut t = [0_u64; 5];
        // Full 128x128 product; each inner sum fits exactly in 128 bits.
        for i in 0..2 {
            let mut carry = 0_u128;
            for j in 0..2 {
                let z = a[i] as u128 * b[j] as u128 + t[i + j] as u128 + carry;
                t[i + j] = z as u64;
                carry = z >> 64;
            }
            t[i + 2] = carry as u64;
        }
        // Cancel one low word per iteration, retaining all upper carries.
        for i in 0..2 {
            let m = t[i].wrapping_mul(self.negative_inverse);
            let mut carry = 0_u128;
            for j in 0..2 {
                let z = m as u128 * n[j] as u128 + t[i + j] as u128 + carry;
                t[i + j] = z as u64;
                carry = z >> 64;
            }
            let mut k = i + 2;
            while carry != 0 {
                let z = t[k] as u128 + carry;
                t[k] = z as u64;
                carry = z >> 64;
                k += 1;
            }
        }
        let u = t[2] as u128 | (t[3] as u128) << 64;
        // REDC gives u < 2*n. If its 129th bit is set, wrapping subtraction
        // removes that bit and yields the exact (nonnegative) u - n.
        if t[4] != 0 || u >= self.modulus {
            u.wrapping_sub(self.modulus)
        } else {
            u
        }
    }

    #[inline]
    fn add(&self, a: &u128, b: &u128) -> u128 {
        let (sum, carry) = a.overflowing_add(*b);
        if carry || sum >= self.modulus {
            sum.wrapping_sub(self.modulus)
        } else {
            sum
        }
    }

    #[inline]
    fn sub(&self, a: &u128, b: &u128) -> u128 {
        if a >= b {
            a - b
        } else {
            self.modulus - (b - a)
        }
    }
}

#[cfg(test)]
#[path = "word/tests.rs"]
mod tests;
