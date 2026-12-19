//! `sympy.ntheory.generate`: stepping between primes, counting them
//! (`primepi`, `compositepi`) and indexing them (`prime`, `composite`).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _};

use crate::NResult;
use crate::primetest::isprime;
use crate::util::big;

mod checkpoints;
pub mod global;
mod lehmer;
mod lmo;
mod segments;
mod sequence;
mod sieve;
mod state;
pub use lehmer::MAX_COUNT;
pub use sequence::{PrimeSequence, count_prime_interval};
pub use sieve::{mobius_upto, primes_in, sieve, totients_upto};
pub use state::{MobiusRange, Sieve, SieveError, TotientRange, bisect_left};
/// The initial high-level SymPy-compatible `Sieve` cache (before extension).
pub const INITIAL_SIEVE_PRIMES: [u64; 6] = [2, 3, 5, 7, 11, 13];

/// `nextprime(n, ith)`: the `ith` prime greater than `n` (`ith >= 1`).
pub fn nextprime_ith(n: &BigInt, ith: u64) -> BigInt {
    let mut i = ith;
    let mut n = n.clone();
    if n < big(2) {
        n = big(2);
        i -= 1;
        if i == 0 {
            return n;
        }
    }
    if n < big(7) {
        return nextprime_slow(&n, i);
    }
    // Candidates are 6*j +/- 1.
    let nn: BigInt = n.div_floor(&big(6)) * 6;
    let mut m;
    if nn == n {
        m = n + 1;
        if isprime(&m) {
            i -= 1;
            if i == 0 {
                return m;
            }
        }
        m += 4;
    } else if &n - &nn == big(5) {
        m = n + 2;
        if isprime(&m) {
            i -= 1;
            if i == 0 {
                return m;
            }
        }
        m += 4;
    } else {
        m = nn + 5;
    }
    loop {
        if isprime(&m) {
            i -= 1;
            if i == 0 {
                return m;
            }
        }
        m += 2;
        if isprime(&m) {
            i -= 1;
            if i == 0 {
                return m;
            }
        }
        m += 4;
    }
}

fn nextprime_slow(n: &BigInt, ith: u64) -> BigInt {
    let mut p = n.clone();
    for _ in 0..ith {
        p += 1;
        while !isprime(&p) {
            p += 1;
        }
    }
    p
}

/// `nextprime(n)`.
pub fn nextprime(n: &BigInt) -> BigInt {
    nextprime_ith(n, 1)
}

/// `prevprime(n)`: the greatest prime less than `n`.
pub fn prevprime(n: &BigInt) -> NResult<BigInt> {
    if *n < big(3) {
        return Err("no preceding primes".into());
    }
    if *n < big(8) {
        return Ok(big(match n.to_u32().unwrap_or(0) {
            3 => 2,
            4 | 5 => 3,
            _ => 5,
        }));
    }
    let nn: BigInt = n.div_floor(&big(6)) * 6;
    let mut m;
    if n - &nn <= BigInt::one() {
        m = nn - 1;
        if isprime(&m) {
            return Ok(m);
        }
        m -= 4;
    } else {
        m = nn + 1;
    }
    loop {
        if isprime(&m) {
            return Ok(m);
        }
        m -= 2;
        if isprime(&m) {
            return Ok(m);
        }
        m -= 4;
    }
}

/// Owned, bounded-memory primes in `[a,b)`, or unbounded above for `None`.
/// Small primes use fixed-size sieve blocks; large bounds use native primality
/// stepping. Construction does not sieve or search for a prime.
#[derive(Clone, Debug)]
pub struct PrimeRange {
    lower: BigInt,
    upper: Option<BigInt>,
    block: Vec<u64>,
    cursor: usize,
    done: bool,
}
impl PrimeRange {
    pub fn new(a: BigInt, b: Option<BigInt>) -> Self {
        Self {
            lower: a.max(big(2)),
            upper: b,
            block: Vec::new(),
            cursor: 0,
            done: false,
        }
    }
}
impl Iterator for PrimeRange {
    type Item = BigInt;
    fn next(&mut self) -> Option<BigInt> {
        loop {
            if let Some(&p) = self.block.get(self.cursor) {
                self.cursor += 1;
                return Some(BigInt::from(p));
            }
            if self.done {
                return None;
            }
            if self.upper.as_ref().is_some_and(|b| self.lower >= *b) {
                self.done = true;
                return None;
            }
            if let Some(lo) = self.lower.to_u64().filter(|lo| *lo < 1 << 32) {
                let hi = (lo + 4096).min(1 << 32).min(
                    self.upper
                        .as_ref()
                        .and_then(|b| b.to_u64())
                        .unwrap_or(u64::MAX),
                );
                self.block = primes_in(lo, hi);
                self.cursor = 0;
                self.lower = BigInt::from(hi);
                continue;
            }
            let p = nextprime(&(&self.lower - 1));
            if self.upper.as_ref().is_some_and(|b| p >= *b) {
                self.done = true;
                return None;
            }
            self.lower = &p + 1;
            return Some(p);
        }
    }
}

/// The primes in `[a, b)`.
pub fn primerange(a: &BigInt, b: &BigInt) -> Vec<BigInt> {
    if let (Some(lo), Some(hi)) = (a.to_u64(), b.to_u64())
        && hi.saturating_sub(lo) < 1 << 32
        && hi < 1 << 62
    {
        return primes_in(lo, hi).into_iter().map(BigInt::from).collect();
    }
    let mut out = vec![];
    let mut p = nextprime(&(a - 1));
    while p < *b {
        out.push(p.clone());
        p = nextprime(&p);
    }
    out
}

/// Exact count of primes at most `n`, within the counting budget.
pub fn primepi_u64(n: u64) -> NResult<u64> {
    if n > MAX_COUNT {
        return Err(format!("prime_count supports arguments up to {MAX_COUNT}"));
    }
    Ok(if n < 2 {
        0
    } else {
        checkpoints::pi(n).unwrap_or_else(|| {
            if n >= 10_000_000_000_000 {
                lmo::count(n)
            } else {
                lehmer::count(n)
            }
        })
    })
}

/// `primepi(n)` for integers.
pub fn primepi(n: &BigInt) -> NResult<BigInt> {
    if *n < big(2) {
        return Ok(BigInt::ZERO);
    }
    let n = n
        .to_u64()
        .ok_or_else(|| format!("prime_count supports arguments up to {MAX_COUNT}"))?;
    Ok(BigInt::from(primepi_u64(n)?))
}

/// The logarithmic integral `li(x)` for `x >= 2`, as a float.
fn li(x: f64) -> f64 {
    // Ramanujan's series.
    let l = x.ln();
    let mut sum = 0.0;
    let mut term = 1.0;
    let mut inner = 0.0;
    for k in 1..200 {
        term *= l / k as f64;
        if (k - 1) % 2 == 0 {
            inner += 1.0 / (2 * ((k - 1) / 2) + 1) as f64;
        }
        let sign = if (k - 1) % 2 == 0 { 1.0 } else { -1.0 };
        let t = sign * term / 2f64.powi(k - 1) * inner;
        sum += t;
        if t.abs() < 1e-17 * sum.abs() {
            break;
        }
    }
    0.577_215_664_901_532_9 + l.ln() + x.sqrt() * sum
}

/// `prime(nth)`: the `nth` prime, `prime(1) == 2`.
pub fn prime(nth: u64) -> NResult<BigInt> {
    if nth < 1 {
        return Err("nth must be a positive integer; prime(1) == 2".into());
    }
    if nth < 100_000 {
        let n = nth as f64;
        let bound = if nth < 6 {
            15.0
        } else {
            n * (n.ln() + n.ln().ln()) + 10.0
        };
        let ps = sieve(bound as usize + 1);
        return Ok(BigInt::from(ps[nth as usize - 1]));
    }
    if let Some(p) = checkpoints::prime(nth) {
        return Ok(BigInt::from(p));
    }
    // Binary search for li(x) ~ nth, count there and walk to the nth prime.
    let n = nth as f64;
    if n * n.ln() > MAX_COUNT as f64 {
        return Err("prime index exceeds the counting budget".into());
    }
    let (mut a, mut b) = (2.0f64, (n * (n.ln() + n.ln().ln())).min(MAX_COUNT as f64));
    while b - a > 1.0 {
        let mid = (a + b) / 2.0;
        if mid == a || mid == b {
            break;
        }
        if li(mid) > n {
            b = mid;
        } else {
            a = mid;
        }
    }
    let mut x = a as u64;
    let mut count = primepi_u64(x)?;
    const STEP: u64 = 1 << 20;
    if count >= nth {
        // Walk down: the primes in (x - STEP, x].
        loop {
            let lo = x.saturating_sub(STEP);
            let ps = primes_in(lo + 1, x + 1);
            let k = ps.len() as u64;
            if count - k < nth {
                return Ok(BigInt::from(ps[(nth - (count - k) - 1) as usize]));
            }
            count -= k;
            x = lo;
        }
    }
    loop {
        if x >= MAX_COUNT {
            return Err("prime index exceeds the counting budget".into());
        }
        let hi = (x + STEP).min(MAX_COUNT);
        let ps = primes_in(x + 1, hi + 1);
        let k = ps.len() as u64;
        if count + k >= nth {
            return Ok(BigInt::from(ps[(nth - count - 1) as usize]));
        }
        count += k;
        x = hi;
    }
}

/// `compositepi(n)`: the number of composites `<= n`.
pub fn compositepi(n: &BigInt) -> NResult<BigInt> {
    if *n < big(4) {
        return Ok(BigInt::ZERO);
    }
    Ok(n - primepi(n)? - 1)
}

/// `composite(nth)`: the `nth` composite, `composite(1) == 4`.
pub fn composite(nth: u64) -> NResult<BigInt> {
    if nth < 1 {
        return Err("nth must be a positive integer; composite(1) == 4".into());
    }
    // The nth composite c satisfies c - pi(c) - 1 == nth with c composite.
    let (mut lo, mut hi) = (4u64, 4u64);
    while hi - primepi_u64(hi)? - 1 < nth {
        if hi == MAX_COUNT {
            return Err("composite index exceeds the counting budget".into());
        }
        hi = (hi * 2).min(MAX_COUNT);
    }
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if mid - primepi_u64(mid)? > nth {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    Ok(BigInt::from(lo))
}

/// `primorial(n, nth)`: the product of the first `n` primes, or of the
/// primes `<= n`.
pub fn primorial(n: u64, nth: bool) -> NResult<BigInt> {
    if n < 1 {
        return Err("primorial argument must be >= 1".into());
    }
    let mut p = BigInt::one();
    if nth {
        let bound = prime(n)?.to_u64().expect("small");
        for q in primes_in(2, bound + 1) {
            p *= q;
        }
    } else {
        for q in primes_in(2, n + 1) {
            p *= q;
        }
    }
    Ok(p)
}

#[cfg(test)]
mod prime_stream_tests;
