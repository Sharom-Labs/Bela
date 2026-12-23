//! The self-initializing quadratic sieve that `factorint` runs on composite
//! cofactors too large for Pollard's methods and ECM pretesting: a
//! Knuth-Schroeppel multiplier, a factor base of machine-word primes,
//! Gray-code polynomial switching, block sieving on bytes, one large prime
//! per relation and Gaussian elimination over GF(2). (`sympy.ntheory.qs`
//! keeps SymPy's own sieve, step for step, in `crate::qs`.)

use std::collections::HashSet;

use num_bigint::{BigInt, BigUint};
use num_integer::Integer as _;
use num_traits::{One as _, Zero as _};

use crate::util::PowMod as _;

mod factor_base;
mod linear_algebra;
mod multiplier;
mod parameters;
mod polynomial;
mod relations;
mod sieve;
mod word;

#[cfg(test)]
#[path = "quadratic_sieve/tests.rs"]
mod tests;

use factor_base::{Built, FactorBase};
use polynomial::{Family, Roots};
use relations::{Collector, Relation};

/// How a run of the sieve ended.
#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    /// A proper factor of `n`.
    Factor(BigInt),
    /// No factor (`n` is a prime power or the sieve ran out of
    /// polynomials).
    Failed,
    /// The caller's check asked to stop.
    Interrupted,
}

/// The largest input the sieve takes, in bits (about 90 digits): beyond it
/// the factor base and the dense matrix grow too large.
pub(crate) const MAXIMUM_BITS: u64 = 300;

/// Extra relations beyond the columns, for enough dependencies.
const EXTRA_RELATIONS: usize = 48;

/// How often the relations are combined before the sieve gives up (every
/// round collects more relations, so this is reached only when the
/// dependencies keep giving trivial square roots).
const MAXIMUM_ATTEMPTS: u32 = 64;

/// Polynomials between two calls of the caller's check.
const POLYNOMIALS_PER_CHECK: u32 = 8;

/// A deterministic xorshift generator for the choice of `a`.
pub(super) struct Random(u64);

impl Random {
    fn new(seed: u64) -> Random {
        Random(seed | 1)
    }
    pub(super) fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound.max(1)
    }
}

/// A proper factor of the odd composite `n`, which is not a perfect power
/// and has no prime factor below the factor base's primes. `keep_going` is
/// called every few polynomials; the sieve stops when it returns false.
pub(crate) fn factor(n: &BigInt, keep_going: &mut dyn FnMut() -> bool) -> Outcome {
    let Some(n_magnitude) = n.to_biguint() else {
        return Outcome::Failed;
    };
    if n_magnitude.bits() > MAXIMUM_BITS || n_magnitude.bits() < 40 {
        return Outcome::Failed;
    }
    if n_magnitude.is_even() {
        return Outcome::Factor(BigInt::from(2));
    }
    let root = n_magnitude.sqrt();
    if &root * &root == n_magnitude {
        return Outcome::Factor(BigInt::from(root));
    }
    let k = multiplier::choose(&n_magnitude);
    let kn = &n_magnitude * k;
    let digits = polynomial::log_of(&kn) / std::f64::consts::LN_10;
    let parameters = parameters::for_digits(digits);
    let mut base = match factor_base::build(&n_magnitude, &kn, parameters.factor_base_size) {
        Built::Base(base) => base,
        Built::Divisor(p) => return Outcome::Factor(BigInt::from(p)),
    };
    let largest = f64::from(*base.primes.last().expect("a nonempty factor base"));
    let half_interval = parameters.half_interval;
    // Primes below this are left out of the sieve: they hit often, and the
    // trial division of a candidate tests them from their roots anyway.
    let small_limit = (largest / 4.0).min(128.0) as u32;
    let first_sieved = base.primes.partition_point(|&p| p < small_limit);
    // `|Q(x)|` stays below about `M*sqrt(k*N/2)`.
    let largest_value = (half_interval as f64).log2()
        + polynomial::log_of(&kn) / std::f64::consts::LN_2 / 2.0
        - 0.5;
    // The primes the sieve skips still divide the values: their expected
    // logarithm is missing from every byte.
    let skipped: f64 = base.primes[..first_sieved]
        .iter()
        .map(|&p| 2.0 * f64::from(p).log2() / f64::from(p))
        .sum();
    let threshold = largest_value - skipped - parameters.threshold_slack * largest.log2();
    let scale = 100.0 / threshold.max(1.0);
    base.logarithms = base
        .primes
        .iter()
        .map(|&p| (f64::from(p).log2() * scale).round().min(255.0) as u8)
        .collect();
    let initial = (128.0 - (threshold * scale).round()).clamp(0.0, 127.0) as u8;
    let large_prime_bound =
        (largest as u64) * parameters.large_prime_multiplier.min(largest as u64 - 1);
    let columns = base.primes.len() + 1;
    let seed = n_magnitude.iter_u64_digits().next().unwrap_or(1) ^ 0x2545_f491_4f6c_dd1d;
    let mut random = Random::new(seed);
    let mut used = HashSet::new();
    let mut roots = Roots {
        first: vec![],
        second: vec![],
    };
    let mut sieve = sieve::Sieve::new();
    // A cap on the partial relations kept, so that memory stays bounded
    // even where the sieve never finishes (far more than the upper sizes
    // collect).
    let mut collector = Collector::new(n, 1 << 20);
    let mut wanted = columns + EXTRA_RELATIONS;
    let mut attempts = 0;
    // The first polynomial already asks, so a host that is stopping now
    // never starts the work.
    let mut since_check = POLYNOMIALS_PER_CHECK;
    let first_usable = first_sieved.max(1);
    loop {
        let Some(mut family) = Family::new(
            &base,
            first_usable,
            &kn,
            half_interval,
            &mut random,
            &mut used,
            &mut roots,
        ) else {
            return Outcome::Failed;
        };
        loop {
            since_check += 1;
            if since_check >= POLYNOMIALS_PER_CHECK {
                since_check = 0;
                if !keep_going() {
                    return Outcome::Interrupted;
                }
            }
            sieve.run(
                &base,
                &roots,
                first_sieved,
                half_interval,
                initial,
                &mut |offset| {
                    collector.check(
                        offset,
                        half_interval,
                        &family,
                        &roots,
                        &base,
                        large_prime_bound,
                    );
                },
            );
            if collector.full.len() >= wanted {
                let (found, more) = combine(&collector.full, &base, columns, n);
                if let Some(f) = found {
                    return Outcome::Factor(f);
                }
                attempts += 1;
                if attempts > MAXIMUM_ATTEMPTS {
                    return Outcome::Failed;
                }
                wanted = collector.full.len() + more;
            }
            if !family.advance(&base, &mut roots) {
                break;
            }
        }
    }
}

/// A proper factor from the dependencies among the full relations, or the
/// number of further relations to collect before trying again.
fn combine(
    relations: &[Relation],
    base: &FactorBase,
    columns: usize,
    n: &BigInt,
) -> (Option<BigInt>, usize) {
    let rows: Vec<Vec<u32>> = relations.iter().map(Relation::odd_columns).collect();
    let (found, deficit) = linear_algebra::dependencies(&rows, columns, 64);
    for dependency in found {
        if let Some(f) = square_root(&dependency, relations, base, columns, n) {
            return (Some(f), 0);
        }
    }
    (None, deficit.max(16))
}

/// `gcd(X - Y, n)` for the dependency's `X**2 = Y**2 mod n`, if proper.
fn square_root(
    dependency: &[usize],
    relations: &[Relation],
    base: &FactorBase,
    columns: usize,
    n: &BigInt,
) -> Option<BigInt> {
    let mut counts = vec![0u32; columns];
    let mut x = BigInt::one();
    let mut large: Vec<u64> = vec![];
    for &i in dependency {
        let relation = &relations[i];
        x = (x * &relation.u).mod_floor(n);
        for &column in &relation.factors {
            counts[column as usize] += 1;
        }
        large.extend_from_slice(&relation.large_primes);
    }
    if counts.iter().any(|c| c % 2 == 1) {
        return None;
    }
    large.sort_unstable();
    if large
        .chunks(2)
        .any(|pair| pair.len() != 2 || pair[0] != pair[1])
    {
        return None;
    }
    let mut y = BigInt::one();
    for (column, &count) in counts.iter().enumerate().skip(1) {
        if count > 0 {
            let p = BigInt::from(base.primes[column - 1]);
            y = (y * p.pow_mod(&BigInt::from(count / 2), n)).mod_floor(n);
        }
    }
    for pair in large.chunks(2) {
        y = (y * pair[0]).mod_floor(n);
    }
    debug_assert_eq!((&x * &x - &y * &y).mod_floor(n), BigInt::zero());
    let g = (x - y).gcd(n);
    (g > BigInt::one() && g < *n).then_some(g)
}

/// The sieve on its own (for tests and timing): `factor` without a check.
#[doc(hidden)]
pub fn sieve_factor(n: &BigUint) -> Option<BigUint> {
    match factor(&BigInt::from(n.clone()), &mut || true) {
        Outcome::Factor(f) => f.to_biguint(),
        _ => None,
    }
}
