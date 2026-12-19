//! The parts of `sympy.ntheory` that the polys need, from `bela-ntheory`.

use num_bigint::BigInt;
use num_traits::ToPrimitive as _;

pub use bela_ntheory::{isprime, isprime_u64, nextprime};

/// `factorint(n)` for machine-size `n`, ascending primes.
pub fn factorint(n: u64) -> Vec<(u64, u32)> {
    if n <= 1 {
        return vec![];
    }
    bela_ntheory::factorint_u64(n)
}

/// `math.log2(n)` for a positive integer of any size.
pub fn log2_big(n: &BigInt) -> f64 {
    let bits = n.bits();
    if bits <= 1000 {
        return n.to_f64().unwrap().log2();
    }
    let shift = bits - 64;
    (n >> shift).to_f64().unwrap().log2() + shift as f64
}

/// `math.log(n)` for a positive integer of any size.
pub fn ln_big(n: &BigInt) -> f64 {
    log2_big(n) * std::f64::consts::LN_2
}

#[cfg(test)]
#[path = "primes/tests.rs"]
mod tests;
