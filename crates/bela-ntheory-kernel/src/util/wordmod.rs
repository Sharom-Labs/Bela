//! Machine-word modular arithmetic with amortized wide division.

/// Native reduction for small moduli; Barrett reduction with a 128-bit
/// reciprocal for wide ones. Operands must be reduced
/// modulo `n` (the harmless unreduced value 1 is also allowed for n=1).
/// Unlike Montgomery arithmetic this retains ordinary residues, including
/// for even moduli: algorithms partitioning on residue values are unchanged.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WordModulus {
    n: u64,
    reciprocal: u128,
}

impl WordModulus {
    pub(crate) fn new(n: u64) -> Self {
        assert_ne!(n, 0, "zero modulus");
        Self {
            n,
            // Below this boundary the full product fits a u64, so native
            // word division is cheaper than constructing a reciprocal.
            reciprocal: if n <= 1 << 32 {
                0
            } else {
                u128::MAX / n as u128
            },
        }
    }

    /// Precompute a repeated factor. Mixed Montgomery reduction keeps the
    /// other operand AND the result in ordinary residue representation.
    pub(crate) fn fixed(self, factor: u64) -> WordMultiplier {
        debug_assert!(factor < self.n || (self.n == 1 && factor == 1));
        let (factor, inverse) = if self.n > 1 << 32 && self.n < 1 << 63 && self.n & 1 == 1 {
            let mut inverse = 1u64;
            for _ in 0..6 {
                inverse = inverse.wrapping_mul(2u64.wrapping_sub(self.n.wrapping_mul(inverse)));
            }
            (
                (((factor as u128) << 64) % self.n as u128) as u64,
                inverse.wrapping_neg(),
            )
        } else {
            (factor, 0)
        };
        WordMultiplier {
            modulus: self,
            factor,
            inverse,
        }
    }

    pub(crate) fn pow(self, mut base: u64, mut exponent: u64) -> u64 {
        let mut result = 1 % self.n;
        base %= self.n;
        while exponent > 0 {
            if exponent & 1 == 1 {
                result = self.mul(result, base);
            }
            base = self.mul(base, base);
            exponent >>= 1;
        }
        result
    }

    #[inline]
    pub(crate) fn mul(self, a: u64, b: u64) -> u64 {
        debug_assert!((a < self.n && b < self.n) || (self.n == 1 && a <= 1 && b <= 1));
        if self.n <= 1 << 32 {
            return a * b % self.n;
        }
        let x = a as u128 * b as u128;
        let (lo, hi) = (x as u64 as u128, x >> 64);
        let (rl, rh) = (self.reciprocal as u64 as u128, self.reciprocal >> 64);
        // High half of the 128x128 product, retaining the carry from all
        // three middle limbs. Each intermediate sum fits in u128.
        let p00 = lo * rl;
        let p01 = lo * rh;
        let p10 = hi * rl;
        let carry = ((p00 >> 64) + p01 as u64 as u128 + p10 as u64 as u128) >> 64;
        let q = hi * rh + (p01 >> 64) + (p10 >> 64) + carry;
        // reciprocal <= 2^128/n and differs by at most 1. Since x <
        // 2^128, q underestimates floor(x/n) by at most one. Thus r < 2n
        // and one subtraction suffices, even for n above 2^63.
        let r = x - q * self.n as u128;
        if r >= self.n as u128 {
            (r - self.n as u128) as u64
        } else {
            r as u64
        }
    }
}

/// A fixed factor, encoded only inside this object. Ordinary residues remain
/// suitable for partitioning, ordering and lookup in discrete-log algorithms.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WordMultiplier {
    modulus: WordModulus,
    factor: u64,
    inverse: u64,
}

impl WordMultiplier {
    #[inline]
    pub(crate) fn mul(self, value: u64) -> u64 {
        if self.inverse == 0 {
            return self.modulus.mul(value, self.factor);
        }
        debug_assert!(value < self.modulus.n);
        let product = value as u128 * self.factor as u128;
        let correction = (product as u64).wrapping_mul(self.inverse);
        // Both products are below 2^127 and their sum fits a u128 because
        // n < 2^63. REDC's result is below 2n; one subtraction suffices.
        let reduced = ((product + correction as u128 * self.modulus.n as u128) >> 64) as u64;
        if reduced >= self.modulus.n {
            reduced - self.modulus.n
        } else {
            reduced
        }
    }
}

#[cfg(test)]
#[path = "wordmod/tests.rs"]
mod tests;
