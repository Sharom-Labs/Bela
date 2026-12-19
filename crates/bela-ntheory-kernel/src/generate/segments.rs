//! Bounded-memory odd segments shared by interval counting and selection.

use core::ops::ControlFlow;

use super::lehmer::prime_table;
use crate::primetest::isprime_u64;

// Above this base limit, marking by every prime up to sqrt(high) would
// cost more than testing the few survivors of the small-prime sieve.
const MAX_BASE: u64 = 10_000_000;
const FILTER_BASE: u64 = 100_000;
const ODDS: usize = 1 << 18;

// `b` can be 2^64, so include the last u64 without overflowing an endpoint.
fn visit<B>(a: u64, b: u128, mut block: impl FnMut(u64, &[u64]) -> ControlFlow<B>) -> Option<B> {
    if u128::from(a) >= b || b <= 2 {
        return None;
    }
    let last = u64::try_from(b - 1).expect("u64 interval");
    let root = last.isqrt();
    let complete_sieve = root <= MAX_BASE;
    let base = prime_table(if complete_sieve { root } else { FILTER_BASE });
    let base_limit = if complete_sieve { root } else { FILTER_BASE };
    if a <= 2
        && let ControlFlow::Break(value) = block(2, &[1])
    {
        return Some(value);
    }
    let mut lo = a.max(3) | 1;
    let mut words = Vec::new();
    while lo <= last {
        let count = ((last - lo) / 2 + 1).min(ODDS as u64) as usize;
        words.resize(count.div_ceil(64), u64::MAX);
        words.fill(u64::MAX);
        if count % 64 != 0 {
            *words.last_mut().expect("nonempty segment") = (1 << (count % 64)) - 1;
        }
        let hi = lo + 2 * (count as u64 - 1);
        for &prime in base.primes.iter().skip(1) {
            let p = u64::from(prime);
            if p > base_limit || p * p > hi {
                break;
            }
            let mut delta = if p * p > lo {
                p * p - lo
            } else {
                (p - lo % p) % p
            };
            if delta % 2 != 0 {
                delta += p;
            }
            for i in (delta as usize / 2..count).step_by(p as usize) {
                words[i / 64] &= !(1 << (i % 64));
            }
        }
        if !complete_sieve {
            for (i, word) in words.iter_mut().enumerate() {
                let mut candidates = *word;
                while candidates != 0 {
                    let bit = candidates.trailing_zeros();
                    let value = lo + 2 * (64 * i as u64 + u64::from(bit));
                    if !isprime_u64(value) {
                        *word &= !(1 << bit);
                    }
                    candidates &= candidates - 1;
                }
            }
        }
        if let ControlFlow::Break(value) = block(lo, &words) {
            return Some(value);
        }
        let Some(next) = hi.checked_add(2) else { break };
        lo = next;
    }
    None
}

fn popcount(words: &[u64]) -> u64 {
    words.iter().map(|w| u64::from(w.count_ones())).sum()
}

pub(super) fn count(a: u64, b: u128) -> u64 {
    let mut total = 0;
    visit::<()>(a, b, |_, words| {
        total += popcount(words);
        ControlFlow::Continue(())
    });
    total
}

/// Zero-based selection, stopping once enough bits have been counted.
pub(super) fn nth(a: u64, b: u128, mut index: u64) -> Option<u64> {
    visit(a, b, |lo, words| {
        for (i, mut word) in words.iter().copied().enumerate() {
            let k = u64::from(word.count_ones());
            if index < k {
                for _ in 0..index {
                    word &= word - 1;
                }
                return ControlFlow::Break(
                    lo + 2 * (64 * i as u64 + u64::from(word.trailing_zeros())),
                );
            }
            index -= k;
        }
        ControlFlow::Continue(())
    })
}

pub(super) fn list(a: u64, b: u128) -> Vec<u64> {
    let mut primes = Vec::new();
    visit::<()>(a, b, |lo, words| {
        for (i, mut word) in words.iter().copied().enumerate() {
            while word != 0 {
                primes.push(lo + 2 * (64 * i as u64 + u64::from(word.trailing_zeros())));
                word &= word - 1;
            }
        }
        ControlFlow::Continue(())
    });
    primes
}
