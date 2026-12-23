//! The Knuth-Schroeppel multiplier: the small square-free `k` for which the
//! sieve values of `k*N` are expected to have the most small prime factors.

use num_bigint::BigUint;

use super::word::{big_mod, is_square_residue};

/// The square-free candidates, below 75.
const CANDIDATES: [u32; 47] = [
    1, 2, 3, 5, 6, 7, 10, 11, 13, 14, 15, 17, 19, 21, 22, 23, 26, 29, 30, 31, 33, 34, 35, 37, 38,
    39, 41, 42, 43, 46, 47, 51, 53, 55, 57, 58, 59, 61, 62, 65, 66, 67, 69, 70, 71, 73, 74,
];

/// The odd primes the score looks at.
const SCORED_PRIME_BOUND: u64 = 2000;

/// The multiplier of the largest Knuth-Schroeppel score for the odd `n`.
pub(super) fn choose(n: &BigUint) -> u32 {
    let primes = crate::generate::global::sieve_primes(3, SCORED_PRIME_BOUND);
    let residues: Vec<u64> = primes
        .iter()
        .map(|&p| u64::from(big_mod(n, p as u32)))
        .collect();
    let n_mod_8 = u64::from(big_mod(n, 8));
    let mut best = (f64::NEG_INFINITY, 1);
    for k in CANDIDATES {
        let k64 = u64::from(k);
        let ln2 = std::f64::consts::LN_2;
        let mut score = -0.5 * f64::from(k).ln();
        score += if k % 2 == 0 {
            0.5 * ln2
        } else {
            match (k64 * n_mod_8) % 8 {
                1 => 2.0 * ln2,
                5 => ln2,
                _ => 0.5 * ln2,
            }
        };
        for (&p, &residue) in primes.iter().zip(&residues) {
            let ln_p = (p as f64).ln();
            if k64 % p == 0 {
                score += ln_p / p as f64;
            } else if is_square_residue(k64 * residue % p, p) {
                score += 2.0 * ln_p / (p - 1) as f64;
            }
        }
        if score > best.0 {
            best = (score, k);
        }
    }
    best.1
}
