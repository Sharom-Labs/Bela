//! The integers modulo a prime with the roots that the coefficients need.

use num_integer::Integer as _;

use super::Stop;
use crate::number::Integer;

pub(super) fn random(state: &mut u64) -> u64 {
    // splitmix64: the same values on every run.
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub(super) fn power(mut b: u64, mut e: u64, p: u64) -> u64 {
    let mut r = 1;
    b %= p;
    while e > 0 {
        if e & 1 == 1 {
            r = r * b % p;
        }
        b = b * b % p;
        e >>= 1;
    }
    r
}

/// Whether `n`, between `2**30` and `2**31`, is prime: Miller-Rabin, whose
/// bases 2, 3, 5, and 7 decide every number below 3,215,031,751.
fn is_prime(n: u64) -> bool {
    if [2, 3, 5, 7, 11, 13, 17, 19, 23].iter().any(|q| n % q == 0) {
        return false;
    }
    let s = (n - 1).trailing_zeros();
    [2, 3, 5, 7].iter().all(|&a| {
        let mut x = power(a, (n - 1) >> s, n);
        if x == 1 || x == n - 1 {
            return true;
        }
        (1..s).any(|_| {
            x = x * x % n;
            x == n - 1
        })
    })
}

fn is_small_prime(n: u64) -> bool {
    n > 1 && (2..n).all(|d| n % d != 0)
}

/// Which elements [`Field::nth_root`] takes a root of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Roots {
    /// Those that stand for positive numbers, whose power `rest` is 1: their
    /// roots are multiplicative.
    Positive,
    /// The same with a minus sign.
    Negative,
    /// All that have one.
    Any,
}

/// The integers modulo `p = split*rest + 1`, with `split` and `rest`
/// coprime and `split` a multiple of `2*root`. An element whose power `rest`
/// is 1 has a root of degree `split`.
pub(super) struct Field {
    pub(super) p: u64,
    pub(super) root: u64,
    split: u64,
    rest: u64,
    /// `1/split` modulo `rest`.
    inverse: u64,
    /// The exponent that takes an element to its part of an order dividing
    /// `split`.
    torsion: u64,
    /// An element of order `split`.
    generator: u64,
}

impl Field {
    pub(super) fn draw(root: u64, state: &mut u64) -> Field {
        // `sqrt(2)` exists only modulo primes that are 1 or 7 modulo 8.
        let split = if root % 2 == 0 { 4 * root } else { 2 * root };
        loop {
            let rest = (1 << 30) / split + random(state) % ((1 << 30) / split);
            let p = split * rest + 1;
            if rest.gcd(&split) != 1 || !is_prime(p) {
                continue;
            }
            let g = (split as i64).extended_gcd(&(rest as i64));
            let inverse = g.x.rem_euclid(rest as i64) as u64;
            let torsion = rest * g.y.rem_euclid(split as i64) as u64;
            let generator = loop {
                let u = power(1 + random(state) % (p - 1), rest, p);
                let primitive = (2..=split)
                    .filter(|q| split % *q == 0 && is_small_prime(*q))
                    .all(|q| power(u, split / q, p) != 1);
                if primitive {
                    break u;
                }
            };
            return Field {
                p,
                root,
                split,
                rest,
                inverse,
                torsion,
                generator,
            };
        }
    }

    pub(super) fn mul(&self, a: u64, b: u64) -> u64 {
        a * b % self.p
    }

    pub(super) fn invert(&self, a: u64) -> Result<u64, Stop> {
        if a == 0 {
            return Err(Stop::Redraw);
        }
        Ok(power(a, self.p - 2, self.p))
    }

    /// A value that has a root: a power `split` of a random element.
    pub(super) fn value(&self, state: &mut u64) -> u64 {
        power(1 + random(state) % (self.p - 1), self.split, self.p)
    }

    /// `(-1)**(k/root)`, the principal one: `I` for a half.
    pub(super) fn unity(&self, k: i64) -> u64 {
        let k = k.rem_euclid(2 * self.root as i64) as u64;
        power(self.generator, self.split / (2 * self.root) * k, self.p)
    }

    /// The power `1/root` of `a`, always the same one.
    pub(super) fn nth_root(&self, a: u64, which: Roots) -> Result<u64, Stop> {
        if a == 0 {
            return Err(Stop::Redraw);
        }
        // `a` is a power of the generator times an element with a root.
        let part = power(a, self.torsion, self.p);
        let allowed = match which {
            Roots::Positive => 0..1,
            Roots::Negative => self.split / 2..self.split / 2 + 1,
            Roots::Any => 0..self.split,
        };
        let e = allowed
            .step_by(self.root as usize)
            .find(|&e| power(self.generator, e, self.p) == part)
            .ok_or(Stop::Redraw)?;
        let positive = self.mul(a, self.invert(part)?);
        let exponent = self.split / self.root * self.inverse % self.rest;
        Ok(self.mul(
            power(positive, exponent, self.p),
            power(self.generator, e / self.root, self.p),
        ))
    }

    pub(super) fn integer(&self, n: &Integer) -> u64 {
        match n.to_i64() {
            Some(n) => n.rem_euclid(self.p as i64) as u64,
            None => {
                let r = n.to_big().mod_floor(&num_bigint::BigInt::from(self.p));
                u64::try_from(r).expect("a residue")
            }
        }
    }

    /// `b**(k/root)` of an integer, the product over its primes.
    pub(super) fn integer_root(&self, n: i64, k: i64) -> Result<u64, Stop> {
        let mut r = if n < 0 { self.unity(k) } else { 1 };
        for (q, e) in prime_factors(n.unsigned_abs())? {
            let v = self.nth_root(q % self.p, Roots::Positive)?;
            let k = k.checked_mul(e as i64).ok_or(Stop::Decline)?;
            r = self.mul(r, self.signed_power(v, k)?);
        }
        Ok(r)
    }

    pub(super) fn signed_power(&self, b: u64, k: i64) -> Result<u64, Stop> {
        let b = if k < 0 { self.invert(b)? } else { b };
        Ok(power(b, k.unsigned_abs(), self.p))
    }
}

/// The prime factors of `n` and their exponents, if trial division finds
/// them quickly.
pub(super) fn prime_factors(mut n: u64) -> Result<Vec<(u64, u32)>, Stop> {
    let mut found = vec![];
    let mut q = 2;
    while n > 1 {
        if q * q > n {
            q = n;
        }
        if q > 100_000 && q != n {
            return Err(Stop::Decline);
        }
        let mut e = 0;
        while n % q == 0 {
            n /= q;
            e += 1;
        }
        if e > 0 {
            found.push((q, e));
        }
        q += 1;
    }
    Ok(found)
}
