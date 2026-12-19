//! Re-iterable prime intervals, sharing the generator and segmented sieve.

use std::sync::OnceLock;

use num_bigint::BigInt;
use num_traits::ToPrimitive;

use super::{MAX_COUNT, PrimeRange, prime, primepi_u64, segments};
use crate::{NResult, isprime, util::big};

// At 10^9, two Lehmer calls take about 0.5 ms versus 1.3 ms to
// sieve a million integers. At 10^12 the two counts take hundreds of
// milliseconds instead. Keep the direct sieve bounded by one million.
fn segment_width(a: u64) -> u128 {
    u128::from((a / 5_000).clamp(4_096, 1_000_000))
}

/// Count an interval with the segmented sieve, without constructing primes.
pub fn count_prime_interval(a: u64, b: u64) -> u64 {
    segments::count(a, u128::from(b))
}

/// Lazy bounded sequence containing the primes in [lower, upper).
#[derive(Debug)]
pub struct PrimeSequence {
    lower: BigInt,
    upper: BigInt,
    count: OnceLock<u64>,
}

impl PrimeSequence {
    pub fn new(lower: BigInt, upper: BigInt) -> Self {
        Self {
            lower: lower.max(big(2)),
            upper,
            count: OnceLock::new(),
        }
    }
    pub fn bounds(&self) -> (&BigInt, &BigInt) {
        (&self.lower, &self.upper)
    }
    pub fn iter(&self) -> PrimeRange {
        PrimeRange::new(self.lower.clone(), Some(self.upper.clone()))
    }
    pub fn is_empty(&self) -> bool {
        self.lower >= self.upper || self.iter().next().is_none()
    }
    pub fn contains(&self, n: &BigInt) -> bool {
        *n >= self.lower && *n < self.upper && isprime(n)
    }
    fn word_bounds(&self) -> NResult<(u64, u128)> {
        self.lower
            .to_u64()
            .zip(self.upper.to_u128())
            .filter(|&(_, b)| b <= 1u128 << 64)
            .ok_or_else(|| "prime range counting requires endpoints at most 2^64".into())
    }
    pub fn len(&self) -> NResult<u64> {
        if self.lower >= self.upper {
            return Ok(0);
        }
        if let Some(&count) = self.count.get() {
            return Ok(count);
        }
        let (a, b) = self.word_bounds()?;
        let count = if b - u128::from(a) <= segment_width(a) {
            segments::count(a, b)
        } else if b - 1 <= u128::from(MAX_COUNT) {
            primepi_u64((b - 1) as u64)? - primepi_u64(a - 1)?
        } else {
            return Err("wide prime range exceeds the prime counting budget".into());
        };
        let _ = self.count.set(count);
        Ok(count)
    }
    pub fn get(&self, index: u64) -> NResult<Option<BigInt>> {
        if self.lower >= self.upper {
            return Ok(None);
        }
        if let Ok((a, b)) = self.word_bounds() {
            if b - u128::from(a) <= segment_width(a) {
                return Ok(segments::nth(a, b, index).map(BigInt::from));
            }
            if index >= 4_096 && b - 1 <= u128::from(MAX_COUNT) {
                if index >= self.len()? {
                    return Ok(None);
                }
                let nth = primepi_u64(a - 1)? + index + 1;
                return Ok(Some(prime(nth)?));
            }
        }
        // Finite prefixes are useful even beyond the range counting budget.
        let index =
            usize::try_from(index).map_err(|_| "prime index exceeds the iteration budget")?;
        Ok(self.iter().nth(index))
    }
}
