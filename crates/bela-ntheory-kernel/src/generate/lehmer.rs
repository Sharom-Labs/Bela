//! Lehmer's prime-counting formula (D. H. Lehmer, *On the exact number
//! of primes less than a given limit*, Illinois J. Math. 3 (1959), 381–388).
//! A small partial-sieve table and rank queries on the sieve keep the
//! inner corrections independent of the size of the original interval.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Bound memory and runtime, especially for arbitrary-size input. At the
/// limit the sieve needs 10^8 bits and fewer than 6 million prime entries.
pub const MAX_COUNT: u64 = 10_000_000_000_000_000;
const MIN_SIEVE: u64 = 1_000_000;
const PHI_X: usize = 1 << 16;
const PHI_A: usize = 64;

pub(super) struct PrimeTable {
    pub(super) limit: u64,
    pub(super) primes: Vec<u32>,
    // Bit i is odd integer 2*i+1. `rank[j]` counts bits in words < j.
    words: Vec<u64>,
    rank: Vec<u32>,
}

impl PrimeTable {
    fn new(limit: u64) -> Self {
        let odds = limit.div_ceil(2) as usize;
        let mut words = vec![u64::MAX; odds.div_ceil(64)];
        words[0] &= !1; // 1 is not prime
        let bit = |n: u64| (n / 2) as usize;
        for p in (3..=limit.isqrt()).step_by(2) {
            let i = bit(p);
            if words[i / 64] & (1 << (i % 64)) == 0 {
                continue;
            }
            for j in (bit(p * p)..odds).step_by(p as usize) {
                words[j / 64] &= !(1 << (j % 64));
            }
        }
        if odds % 64 != 0 {
            *words.last_mut().expect("nonempty sieve") &= (1 << (odds % 64)) - 1;
        }
        let mut rank = Vec::with_capacity(words.len());
        let mut primes = vec![2];
        for (j, &word) in words.iter().enumerate() {
            rank.push(primes.len() as u32);
            let mut left = word;
            while left != 0 {
                let i = 64 * j + left.trailing_zeros() as usize;
                primes.push((2 * i + 1) as u32);
                left &= left - 1;
            }
        }
        Self {
            limit,
            primes,
            words,
            rank,
        }
    }

    fn pi(&self, x: u64) -> u64 {
        if x < 2 {
            return 0;
        }
        let i = ((x - 1) / 2) as usize;
        let j = i / 64;
        let mask = u64::MAX >> (63 - i % 64);
        u64::from(self.rank[j] + (self.words[j] & mask).count_ones())
    }
}

pub(super) fn prime_table(limit: u64) -> Arc<PrimeTable> {
    static TABLE: OnceLock<Mutex<Arc<PrimeTable>>> = OnceLock::new();
    let base = TABLE.get_or_init(|| Mutex::new(Arc::new(PrimeTable::new(MIN_SIEVE))));
    let mut table = base.lock().unwrap_or_else(|e| e.into_inner());
    if table.limit < limit {
        *table = Arc::new(PrimeTable::new(limit));
    }
    table.clone()
}

fn phi_table(primes: &[u32]) -> &'static [u16] {
    static PHI: OnceLock<Vec<u16>> = OnceLock::new();
    PHI.get_or_init(|| {
        let mut table = vec![0; PHI_A * PHI_X];
        for (x, value) in table[..PHI_X].iter_mut().enumerate() {
            *value = x as u16;
        }
        for a in 1..PHI_A {
            let p = primes[a - 1] as usize;
            for x in 0..PHI_X {
                table[a * PHI_X + x] = table[(a - 1) * PHI_X + x] - table[(a - 1) * PHI_X + x / p];
            }
        }
        table
    })
}

pub(super) fn cube_root(x: u64) -> u64 {
    // Floating point only supplies a seed; correct it with integer products.
    let mut cube = (x as f64).cbrt() as u64;
    let pow3 = |c: u64| u128::from(c).pow(3);
    while pow3(cube + 1) <= u128::from(x) {
        cube += 1;
    }
    while pow3(cube) > u128::from(x) {
        cube -= 1;
    }
    cube
}

struct Counter<'a> {
    table: &'a PrimeTable,
    phi: &'static [u16],
    memo: HashMap<u64, u64>,
}

impl Counter<'_> {
    // phi(x,a) counts integers in [1,x] not divisible by the first a primes.
    fn phi(&self, x: u64, a: usize) -> u64 {
        if a == 0 {
            return x;
        }
        if x < PHI_X as u64 && a < PHI_A {
            return u64::from(self.phi[a * PHI_X + x as usize]);
        }
        let p = u64::from(self.table.primes[a - 1]);
        if x <= p {
            return u64::from(x != 0);
        }
        if x <= self.table.limit && x < p * p {
            return self.table.pi(x) - a as u64 + 1;
        }
        // For the first six primes, divisibility repeats every 30030.
        if a == 6 {
            let row = &self.phi[6 * PHI_X..7 * PHI_X];
            return x / 30_030 * u64::from(row[30_030]) + u64::from(row[(x % 30_030) as usize]);
        }
        self.phi(x, a - 1) - self.phi(x / p, a - 1)
    }

    fn pi(&mut self, x: u64) -> u64 {
        if x <= self.table.limit {
            return self.table.pi(x);
        }
        if let Some(&value) = self.memo.get(&x) {
            return value;
        }
        let root = x.isqrt();
        let a = self.table.pi(root.isqrt());
        let b = self.table.pi(root);
        let c = self.table.pi(cube_root(x));
        let mut result = self.phi(x, a as usize) + (b + a - 2) * (b - a + 1) / 2;
        // Count the products of two and three primes left after sieving by
        // p_1,...,p_a. Four such prime factors would exceed x.
        for i in a..b {
            let w = x / u64::from(self.table.primes[i as usize]);
            result -= self.pi(w);
            if i < c {
                let end = self.table.pi(w.isqrt());
                for j in i..end {
                    // Both primes are greater than x^(1/4), so the
                    // quotient is already in the lookup table.
                    let q = w / u64::from(self.table.primes[j as usize]);
                    result -= self.table.pi(q) - j;
                }
            }
        }
        self.memo.insert(x, result);
        result
    }
}

pub(super) fn count(n: u64) -> u64 {
    let table = prime_table(n.isqrt());
    if n <= table.limit {
        return table.pi(n);
    }
    Counter {
        table: &table,
        phi: phi_table(&table.primes),
        memo: HashMap::new(),
    }
    .pi(n)
}
