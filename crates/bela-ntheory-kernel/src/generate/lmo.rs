//! Extended Meissel–Lehmer: Lagarias, Miller and Odlyzko, *Computing π(x):
//! The Meissel–Lehmer Method*, Math. Comp. 44 (1985), 537–560, §3.
//!
//! Truncate the partial-sieve tree when the squarefree product exceeds
//! y = floor(cuberoot(x)). Sweep the quotients through one segmented sieve,
//! accumulating both the special leaves and P2. Work is O(x^(2/3+ε));
//! no list of all primes up to x^(2/3) is retained.

use super::lehmer::{cube_root, prime_table};

const WHEEL_PRIMES: [u64; 4] = [2, 3, 5, 7];
const PERIOD: usize = 210;

/// Prefix counts for numbers coprime to each prefix of the wheel.
fn wheel() -> [[u16; PERIOD + 1]; WHEEL_PRIMES.len() + 1] {
    let mut rows = [[0; PERIOD + 1]; WHEEL_PRIMES.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        for n in 1..=PERIOD {
            row[n] = row[n - 1] + u16::from(WHEEL_PRIMES[..i].iter().all(|p| n as u64 % p != 0));
        }
    }
    rows
}

fn wheel_phi(row: &[u16; PERIOD + 1], x: u64) -> u64 {
    x / PERIOD as u64 * u64::from(row[PERIOD]) + u64::from(row[(x % PERIOD as u64) as usize])
}

fn mobius_and_least(y: usize, primes: &[u32]) -> (Vec<i8>, Vec<u32>) {
    let mut mu = vec![1i8; y + 1];
    let mut least = vec![u32::MAX; y + 1];
    for &p in primes {
        for k in (p as usize..=y).step_by(p as usize) {
            mu[k] = -mu[k];
            if least[k] == u32::MAX {
                least[k] = p;
            }
        }
        if let Some(square) = p.checked_mul(p) {
            for k in (square as usize..=y).step_by(square as usize) {
                mu[k] = 0;
            }
        }
    }
    (mu, least)
}

struct RankBlock {
    words: Vec<u64>,
    ranks: Vec<u32>,
}

impl RankBlock {
    fn new(lo: u64, hi: u64, row: &[u16; PERIOD + 1]) -> Self {
        debug_assert!(lo % 2 == 1);
        let odds = ((hi - lo) / 2 + 1) as usize;
        let mut masks = [0u64; PERIOD / 2];
        for (j, mask) in masks.iter_mut().enumerate() {
            for bit in 0..64 {
                let n = ((lo - 1 + 2 * (64 * j + bit) as u64) % PERIOD as u64) as usize + 1;
                *mask |= u64::from(row[n] != row[n - 1]) << bit;
            }
        }
        let mut words: Vec<u64> = masks.into_iter().cycle().take(odds.div_ceil(64)).collect();
        if odds % 64 != 0 {
            *words.last_mut().expect("nonempty block") &= (1 << (odds % 64)) - 1;
        }
        let mut ranks = vec![0; words.len() + 1];
        for (i, word) in words.iter().enumerate() {
            let j = i + 1;
            ranks[j] += word.count_ones();
            let parent = j + (j & j.wrapping_neg());
            if parent < ranks.len() {
                ranks[parent] += ranks[j];
            }
        }
        Self { words, ranks }
    }

    /// Number of survivors at odd indices 0 through i inclusive.
    fn rank(&self, i: usize) -> u64 {
        let mut j = i / 64;
        let mut sum = (self.words[j] & (u64::MAX >> (63 - i % 64))).count_ones();
        while j != 0 {
            sum += self.ranks[j];
            j &= j - 1;
        }
        u64::from(sum)
    }

    fn remove(&mut self, i: usize, update_rank: bool) -> bool {
        let word = &mut self.words[i / 64];
        let bit = 1 << (i % 64);
        if *word & bit == 0 {
            return false;
        }
        *word &= !bit;
        if update_rank {
            let mut j = i / 64 + 1;
            while j < self.ranks.len() {
                self.ranks[j] -= 1;
                j += j & j.wrapping_neg();
            }
        }
        true
    }
}

/// A special leaf m*p crosses y and has p as its smallest factor.
/// Its quotient is in [lo,hi], so only the indicated m can contribute.
fn leaves(x: u64, y: u64, p: u64, lo: u64, hi: u64) -> std::ops::RangeInclusive<usize> {
    // Divide in two steps to avoid an overflow from (hi+1)*p.
    let mp_min = (x / (hi + 1)).max(y);
    let mp_max = x / lo;
    (((mp_min / p + 1).max(p + 1)) as usize)..=((mp_max / p).min(y) as usize)
}

pub(super) fn count(x: u64) -> u64 {
    let root = x.isqrt();
    let y = cube_root(x);
    let table = prime_table(root);
    let b = table.primes.partition_point(|&p| u64::from(p) <= root);
    let a = table.primes.partition_point(|&p| u64::from(p) <= y);
    let base = &table.primes[..a];
    let z = x / (y + 1);
    let (mu, least) = mobius_and_least(y as usize, base);
    let mut phi: i128 = (1..=y as usize)
        .map(|m| i128::from(mu[m]) * i128::from(x / m as u64))
        .sum();
    let rows = wheel();
    let mut prior = vec![0u64; a];
    let mut fully_sieved = 0;
    let mut p_index = b;
    let mut p2_sum = 0;
    // Width grows with y, bounding per-block prime setup work. An even
    // width keeps every segment's first integer odd.
    let block = (8 * y).max(1 << 17);
    for lo in (1..=z).step_by(block as usize) {
        let hi = (lo + block - 1).min(z);
        let mut bitmap = RankBlock::new(lo, hi, &rows[WHEEL_PRIMES.len()]);
        let mut remaining = bitmap
            .words
            .iter()
            .map(|w| u64::from(w.count_ones()))
            .sum::<u64>();
        let largest_leaf_prime = (x / lo).isqrt();
        // The first four sieve stages have closed, periodic counts.
        for (i, &p) in WHEEL_PRIMES.iter().enumerate() {
            for m in leaves(x, y, p, lo, hi) {
                if least[m] > p as u32 && mu[m] != 0 {
                    phi -= i128::from(mu[m]) * i128::from(wheel_phi(&rows[i], x / (m as u64 * p)));
                }
            }
        }
        for (i, &p) in base.iter().enumerate().skip(WHEEL_PRIMES.len()) {
            let p = u64::from(p);
            if p <= largest_leaf_prime {
                for m in leaves(x, y, p, lo, hi) {
                    if least[m] > p as u32 && mu[m] != 0 {
                        let q = x / (m as u64 * p);
                        let part = prior[i] + bitmap.rank(((q - lo) / 2) as usize);
                        phi -= i128::from(mu[m]) * i128::from(part);
                    }
                }
                prior[i] += remaining;
            }
            let mut delta = (p - lo % p) % p;
            if delta % 2 != 0 {
                delta += p;
            }
            for j in ((delta / 2) as usize..=((hi - lo) / 2) as usize).step_by(p as usize) {
                remaining -= u64::from(bitmap.remove(j, p <= largest_leaf_prime));
            }
        }
        // Quotients x/p (p > y) are traversed in ascending order. The
        // complete sieve at this height leaves only primes > y and 1.
        // Accumulate local prefix popcounts in order, since ranks above
        // the last special-leaf prime were deliberately no longer updated.
        let (mut word, mut seen) = (0, 0u64);
        while p_index > a {
            let p = u64::from(table.primes[p_index - 1]);
            let q = x / p;
            if q > hi {
                break;
            }
            let i = ((q - lo) / 2) as usize;
            while word < i / 64 {
                seen += u64::from(bitmap.words[word].count_ones());
                word += 1;
            }
            let tail = (bitmap.words[word] & (u64::MAX >> (63 - i % 64))).count_ones();
            p2_sum += fully_sieved + seen + u64::from(tail) + a as u64 - 1;
            p_index -= 1;
        }
        fully_sieved += remaining;
    }
    debug_assert_eq!(p_index, a);
    let (a, b) = (a as i128, b as i128);
    (phi + a - 1 + b * (b - 1) / 2 - a * (a - 1) / 2 - i128::from(p2_sum)) as u64
}

#[cfg(test)]
mod tests;
