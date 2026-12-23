//! The factor base: the primes `p` modulo which `k*N` is a square, each
//! with a square root of `k*N` and its logarithm.

use num_bigint::BigUint;

use super::word::{big_mod, is_square_residue, square_root_mod};

/// The factor base of `k*N`.
pub(super) struct FactorBase {
    pub primes: Vec<u32>,
    /// `sqrt(k*N) mod p`.
    pub roots: Vec<u32>,
    /// `log2(p)`, in the sieve's scaled units (set by the sieve).
    pub logarithms: Vec<u8>,
    /// `u64::MAX / p + 1`, for the divisibility test of the trial division.
    pub magic: Vec<u64>,
}

/// Whether `p` divides `n`, from `magic = u64::MAX / p + 1` and `n < 2**32`
/// (Lemire, Kaser and Kurz, "Faster remainder by direct computation",
/// 2019).
#[inline]
pub(super) fn divides(magic: u64, n: u32) -> bool {
    u64::from(n).wrapping_mul(magic) <= magic - 1
}

/// What building the factor base found.
pub(super) enum Built {
    Base(FactorBase),
    /// A prime of the base divides `N` itself.
    Divisor(u32),
}

/// The first `size` primes modulo which `kn` is a square (or which divide
/// `k`), checking each against `n`.
pub(super) fn build(n: &BigUint, kn: &BigUint, size: usize) -> Built {
    let mut base = FactorBase {
        primes: Vec::with_capacity(size),
        roots: Vec::with_capacity(size),
        logarithms: vec![],
        magic: Vec::with_capacity(size),
    };
    // About `2*size*ln(2*size)` integers hold `size` primes of half density.
    let mut bound = ((2 * size + 100) as f64 * ((2 * size + 100) as f64).ln() * 1.2) as u64;
    let mut low = 2;
    loop {
        for p in crate::generate::global::sieve_primes(low, bound) {
            let p32 = p as u32;
            if big_mod(n, p32) == 0 {
                return Built::Divisor(p32);
            }
            let residue = u64::from(big_mod(kn, p32));
            if p == 2 || residue == 0 || is_square_residue(residue, p) {
                base.primes.push(p32);
                base.roots.push(square_root_mod(residue, p) as u32);
                base.magic.push(u64::MAX / p + 1);
                if base.primes.len() == size {
                    return Built::Base(base);
                }
            }
        }
        low = bound;
        bound *= 2;
    }
}
