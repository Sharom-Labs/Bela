//! Sieves: the primes below a bound, the primes of an interval (the
//! segments `Sieve._primerange` adds), and the totient and Mobius tables
//! behind `Sieve.totientrange` and `Sieve.mobiusrange`.

/// The primes below `limit` (Eratosthenes).
pub fn sieve(limit: usize) -> Vec<u64> {
    if limit < 3 {
        return vec![];
    }
    let mut comp = vec![false; limit];
    let mut out = vec![2u64];
    let mut i = 3;
    while i < limit {
        if !comp[i] {
            out.push(i as u64);
            let mut j = i * i;
            while j < limit {
                comp[j] = true;
                j += 2 * i;
            }
        }
        i += 2;
    }
    out
}

/// The primes `p` with `a <= p < b`.
pub fn primes_in(a: u64, b: u64) -> Vec<u64> {
    super::segments::list(a, u128::from(b))
}

/// Euler's totient of `0..b` (`phi(0) = 0`).
pub fn totients_upto(b: usize) -> Vec<u64> {
    let mut t: Vec<u64> = (0..b as u64).collect();
    for i in 2..b {
        if t[i] == i as u64 {
            let mut j = i;
            while j < b {
                t[j] -= t[j] / i as u64;
                j += i;
            }
        }
    }
    t
}

/// The Mobius function of `0..b` (`mu(0) = 0`).
pub fn mobius_upto(b: usize) -> Vec<i32> {
    let mut m = vec![0i32; b];
    if b > 1 {
        m[1] = 1;
    }
    for i in 1..b {
        let mi = m[i];
        if mi == 0 {
            continue;
        }
        let mut j = 2 * i;
        while j < b {
            m[j] -= mi;
            j += i;
        }
    }
    m
}
