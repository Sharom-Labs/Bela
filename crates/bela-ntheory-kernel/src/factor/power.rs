//! Perfect powers: `_perfect_power` (the largest exponent) and
//! `perfect_power` with SymPy's `candidates`, `big` and `factor` options.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use crate::generate::{nextprime, primes_in};
use crate::primetest::isprime_u64;
use crate::util::{big, iroot, log2, remove};

/// Count some divisions of `n` by small numbers and say whether a limit or the
/// user ends the search. What it gives then is not used ([`bela_par::work`]).
fn ended(n: &BigInt) -> bool {
    bela_par::work::charge(1 + (n.bits() >> 12) as usize);
    // A long number takes milliseconds for each step.
    if n.bits() > 1 << 20 {
        bela_par::work::stop_now()
    } else {
        bela_par::work::stop()
    }
}

/// Whether `n < b**e`. Their lengths mostly tell without the power.
fn below_power(n: &BigInt, b: u64, e: u64) -> bool {
    let (bits, long) = (n.bits(), 64 - u64::from(b.leading_zeros()));
    if bits > long * e {
        false
    } else {
        bits <= (long - 1) * e || *n < num_traits::pow(BigInt::from(b), e as usize)
    }
}

/// Whether the large `n` can be a power `k`, by its residues modulo a few
/// primes `q` with `k | q - 1`, where only one residue in `k` is one. Much
/// quicker than the root.
pub fn may_be_power(n: &BigInt, k: u64) -> bool {
    // The primes are not much above `k`: their squares have to fit a word.
    if n.bits() <= 256 || k == 0 || k >> 24 != 0 {
        return true;
    }
    let step = if k % 2 == 0 { k } else { 2 * k };
    let primes = (1..).map(|m| m * step + 1).filter(|&q| isprime_u64(q));
    primes.take(3).all(|q| {
        let mut base = (n % q).to_u64().expect("a residue");
        let mut exponent = (q - 1) / k;
        let mut power = 1;
        while exponent > 0 {
            if exponent & 1 == 1 {
                power = power * base % q;
            }
            base = base * base % q;
            exponent >>= 1;
        }
        // 0 for a multiple of `q`, which says nothing.
        power <= 1
    })
}

/// Count the root of `n` as work, and tell whether a limit still allows it.
pub fn allows_root(n: &BigInt) -> bool {
    bela_par::work::charge_with(|| {
        let words = usize::try_from(n.bits() / 64).unwrap_or(usize::MAX);
        words.saturating_mul(words.isqrt()) / 12
    });
    !bela_par::work::stop()
}

/// `_perfect_power(n, next_p)`: `(b, e)` with `b**e == n` and `e > 1` as
/// large as possible, or None. `n` has no prime factor below `next_p`.
/// SymPy's steps in order: small `n` by trial division; the power of two
/// from the low bits; square roots while `n % 8 == 1`; trial division up to
/// `bits/27 + 24`, trying the root as soon as the exponent gcd shrinks; then
/// the roots for the remaining prime exponents. Where a limit on the work ends,
/// the answer is `None`, which the caller doesn't use then.
pub fn perfect_power_max(n: &BigInt, next_p: u64) -> Option<(BigInt, u64)> {
    if *n <= big(3) {
        return None;
    }
    let mut n = n.clone();
    let mut next_p = next_p;
    let mut factors: Vec<(BigInt, u64)> = vec![];
    let mut g = 0u64;
    let mut multi = 1u64;
    let prod = |factors: &[(BigInt, u64)], g: u64| -> BigInt {
        factors
            .iter()
            .map(|(p, e)| num_traits::pow(p.clone(), (e / g) as usize))
            .product()
    };
    let done = |n: BigInt, mut factors: Vec<(BigInt, u64)>, g: u64, multi: u64| {
        let g = g.gcd(&multi);
        if g == 1 {
            return None;
        }
        factors.push((n, multi));
        Some((prod(&factors, g), g))
    };

    if n <= big(1_000_000) {
        let mut m = n.to_u64().unwrap();
        for p in primes_in(next_p.max(2), 1000) {
            let mut t = 0;
            while m % p == 0 {
                m /= p;
                t += 1;
            }
            if t > 0 {
                factors.push((BigInt::from(p), t));
            }
        }
        if m > 1 {
            return None;
        }
        let g = factors.iter().fold(0, |g, (_, e)| g.gcd(e));
        if g == 1 {
            return None;
        }
        return Some((prod(&factors, g), g));
    }

    if next_p < 3 {
        g = n.trailing_zeros().unwrap_or(0);
        if g > 0 {
            if g == 1 {
                return None;
            }
            n >>= g;
            factors.push((big(2), g));
            if n.is_one() {
                return Some((big(2), g));
            }
            let (m, exact) = iroot(&n, g as u32);
            if exact {
                return Some((m * 2, g));
            } else if isprime_u64(g) {
                return None;
            }
        }
        next_p = 3;
    }

    while (&n & BigInt::from(7)).is_one() && may_be_power(&n, 2) {
        if !allows_root(&n) {
            return None;
        }
        let (m, exact) = iroot(&n, 2);
        if !exact {
            break;
        }
        n = m;
        multi <<= 1;
    }
    let cube = |p: u64| num_traits::pow(BigInt::from(p), 3);
    if n < cube(next_p) {
        return done(n, factors, g, multi);
    }

    let tf_max = n.bits() / 27 + 24;
    if next_p < tf_max {
        for p in primes_in(next_p, tf_max) {
            let pb = BigInt::from(p);
            if ended(&n) {
                return None;
            }
            let (m, t) = remove(&n, &pb);
            if t == 0 {
                continue;
            }
            n = m;
            let t = t * multi;
            let g2 = g.gcd(&t);
            if g2 == 1 {
                return None;
            }
            factors.push((pb, t));
            if n.is_one() {
                return Some((prod(&factors, g2), g2));
            } else if g == 0 || g2 < g {
                g = g2;
                let (m, exact) = iroot(&num_traits::pow(n.clone(), multi as usize), g as u32);
                if exact {
                    return Some((m * prod(&factors, g), g));
                } else if isprime_u64(g) {
                    return None;
                }
            }
        }
        next_p = tf_max;
    }
    if n < cube(next_p) {
        return done(n, factors, g, multi);
    }

    let prime_iter: Vec<u64> = if g > 0 {
        let odd = g >> g.trailing_zeros();
        prime_divisors(odd)
    } else {
        let lim = (log2(&n) / (next_p as f64).log2()) as u64 + 2;
        primes_in(3, lim)
    };
    let mut logn = log2(&n);
    let threshold = logn / 40.0;
    for p in prime_iter {
        if ended(&n) {
            return None;
        }
        if threshold < p as f64 {
            loop {
                let b = 2f64.powf(logn / p as f64);
                let rb = (b + 0.5) as u64;
                if (rb as f64 - b).abs() < 0.01
                    && num_traits::pow(BigInt::from(rb), p as usize) == n
                {
                    n = BigInt::from(rb);
                    multi *= p;
                    logn = log2(&n);
                } else {
                    break;
                }
            }
        } else {
            while may_be_power(&n, p) {
                if !allows_root(&n) {
                    return None;
                }
                let (m, exact) = iroot(&n, p as u32);
                if !exact {
                    break;
                }
                n = m;
                multi *= p;
                logn = log2(&n);
            }
        }
        if below_power(&n, next_p, p + 2) {
            break;
        }
    }
    done(n, factors, g, multi)
}

fn prime_divisors(mut g: u64) -> Vec<u64> {
    let mut out = vec![];
    let mut p = 2;
    while p * p <= g {
        if g % p == 0 {
            out.push(p);
            while g % p == 0 {
                g /= p;
            }
        }
        p += 1;
    }
    if g > 1 {
        out.push(g);
    }
    out
}

/// `perfect_power(n, candidates, big, factor)` for an integer `n >= 0`.
pub fn perfect_power(
    n: &BigInt,
    candidates: Option<&[u64]>,
    big_: bool,
    factor: bool,
) -> Option<(BigInt, u64)> {
    if candidates.is_none() && big_ {
        return perfect_power_max(n, 2);
    }
    if *n <= big(3) {
        return None;
    }
    let logn = log2(n);
    let max_possible = logn as u64 + 2;
    let last = (n % 10u32).to_u32().unwrap_or(0);
    let not_square = [2, 3, 7, 8].contains(&last);
    let min_possible = 2 + not_square as u64;
    if let Some(cands) = candidates.filter(|c| !c.is_empty()) {
        let mut cs: Vec<u64> = cands
            .iter()
            .copied()
            .filter(|&i| min_possible <= i && i < max_possible)
            .collect();
        cs.sort_unstable();
        cs.dedup();
        if n.is_even() {
            let e = n.trailing_zeros().unwrap_or(0);
            cs.retain(|&i| e % i == 0);
        }
        if big_ {
            cs.reverse();
        }
        for e in cs {
            if ended(n) {
                return None;
            }
            let (r, ok) = iroot(n, e as u32);
            if ok {
                return Some((r, e));
            }
        }
        return None;
    }
    let cands = primes_in(min_possible, max_possible);
    let mut fac = BigInt::from(2 + (n % 2u32).to_u32().unwrap_or(0));
    for e in cands {
        if ended(n) {
            return None;
        }
        let cur = fac.clone();
        fac = nextprime(&fac);
        if factor && (n % &cur).is_zero() {
            let (_, mut e) = remove(n, &cur);
            if e == 1 {
                return None;
            }
            let (mut r, exact) = iroot(n, e as u32);
            if !exact {
                let m = n / num_traits::pow(cur.clone(), e as usize);
                let divs: Vec<u64> = (1..=e).filter(|d| e % d == 0).collect();
                let (rr, ee) = perfect_power(&m, Some(&divs), true, true)?;
                r = num_traits::pow(cur.clone(), (e / ee) as usize) * rr;
                e = ee;
            }
            if !big_ {
                let p0 = prime_divisors(e)[0];
                if p0 != e {
                    r = num_traits::pow(r, (e / p0) as usize);
                    e = p0;
                }
            }
            return Some((r, e));
        }
        if logn / (e as f64) < 40.0 {
            let b = 2f64.powf(logn / e as f64);
            if ((b + 0.5).trunc() - b).abs() > 0.01 {
                continue;
            }
        }
        let (r, exact) = iroot(n, e as u32);
        if exact {
            return Some((r, e));
        }
    }
    None
}

#[cfg(test)]
#[path = "power/tests.rs"]
mod tests;
