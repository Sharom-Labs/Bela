//! Trial division: `_factorint_small` (by 2, 3 and the numbers `6k +/- 1`)
//! and `_trial` (by given candidates).

use num_bigint::BigInt;
use num_traits::Zero as _;

use super::{Factors, Hooks};
use crate::util::{big, bit_scan1, remove};

/// `_factorint_small(factors, n, limit, fail_max, next_p)`: divides out the
/// factors below `limit`, stopping after `fail_max` consecutive misses.
/// Returns `(n, next_p)`, `next_p == 0` when `n` is fully factored.
pub(crate) fn factorint_small(
    factors: &mut Factors,
    n: BigInt,
    limit: u64,
    fail_max: u64,
    next_p: u64,
) -> (BigInt, u64) {
    let mut n = n;
    let done = |n: BigInt, d: u64| -> (BigInt, u64) {
        if BigInt::from(d) * BigInt::from(d) <= n {
            (n, d)
        } else {
            (n, 0)
        }
    };
    let limit2 = BigInt::from(limit) * BigInt::from(limit);
    let mut threshold2 = n.clone().min(limit2.clone());
    let mut next_p = next_p;
    if next_p < 3 {
        if !n.bit(0) {
            let m = bit_scan1(&n);
            factors.set(big(2), m);
            n >>= m;
            threshold2 = n.clone().min(limit2.clone());
        }
        next_p = 3;
        if threshold2 < big(9) {
            return done(n, next_p);
        }
    }
    if next_p < 5 {
        if (&n % 3u32).is_zero() {
            let (q, m) = remove(&n, &big(3));
            n = q;
            factors.set(big(3), m);
            threshold2 = n.clone().min(limit2.clone());
        }
        next_p = 5;
        if threshold2 < big(25) {
            return done(n, next_p);
        }
    }
    let p6 = next_p % 6;
    next_p = (next_p as i64 + if p6 < 2 { -1 } else { 5 } - p6 as i64) as u64;
    let mut fails = 0;
    let mut try_p = |n: &mut BigInt, p: u64, fails: &mut u64, threshold2: &mut BigInt| {
        if (&*n % p).is_zero() {
            let (q, m) = remove(n, &BigInt::from(p));
            *n = q;
            factors.set(BigInt::from(p), m);
            *fails = 0;
            *threshold2 = n.clone().min(limit2.clone());
        } else {
            *fails += 1;
        }
    };
    while fails < fail_max {
        try_p(&mut n, next_p, &mut fails, &mut threshold2);
        next_p += 2;
        if threshold2 < BigInt::from(next_p) * BigInt::from(next_p) {
            return done(n, next_p);
        }
        try_p(&mut n, next_p, &mut fails, &mut threshold2);
        next_p += 4;
        if threshold2 < BigInt::from(next_p) * BigInt::from(next_p) {
            return done(n, next_p);
        }
    }
    done(n, next_p)
}

/// `_trial(factors, n, candidates, verbose)`: `(n, found)`.
pub(crate) fn trial(
    factors: &mut Factors,
    n: BigInt,
    candidates: &[BigInt],
    verbose: bool,
    hooks: &mut dyn Hooks,
) -> (BigInt, bool) {
    let before: Vec<BigInt> = factors.keys();
    let count = factors.len();
    let mut n = n;
    for d in candidates {
        if (&n % d).is_zero() {
            if n != *d {
                hooks.cache_set(&n, d);
            }
            let (q, m) = remove(&(&n / d), d);
            n = q;
            factors.set(d.clone(), m + 1);
        }
    }
    if verbose {
        let mut new: Vec<BigInt> = factors
            .keys()
            .into_iter()
            .filter(|k| !before.contains(k))
            .collect();
        new.sort();
        for k in new {
            let e = factors.get(&k).unwrap_or(0);
            hooks.print(super::factor_msg(&k, e));
        }
    }
    (n, factors.len() != count)
}
