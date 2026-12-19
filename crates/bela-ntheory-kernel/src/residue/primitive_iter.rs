//! Bounded-memory primitive-root enumeration, in the same order as the
//! vector-returning helpers. Small lift values stay unboxed until requested.

use super::*;
use crate::util::PowMod as _;

/// A primitive root without forcing a heap allocation for a machine word.
pub enum PrimitiveRootValue {
    Word(u64),
    Big(BigInt),
}

impl PrimitiveRootValue {
    pub fn into_bigint(self) -> BigInt {
        match self {
            Self::Word(n) => n.into(),
            Self::Big(n) => n,
        }
    }

    fn doubled(self, pe: &BigInt) -> Self {
        match self {
            Self::Word(n) if n % 2 == 0 => {
                if let Some(sum) = pe.to_u64().and_then(|pe| n.checked_add(pe)) {
                    Self::Word(sum)
                } else {
                    Self::Big(BigInt::from(n) + pe)
                }
            }
            Self::Big(n) if n.is_even() => Self::Big(n + pe),
            other => other,
        }
    }
}

struct PrimeRoots {
    p: BigInt,
    pm1: BigInt,
    g: BigInt,
    k: BigInt,
    first: bool,
}

impl PrimeRoots {
    fn new(p: &BigInt) -> Self {
        Self {
            p: p.clone(),
            pm1: p - 1,
            g: least_primitive_root_prime(p),
            k: big(3),
            first: true,
        }
    }
    fn next(&mut self) -> Option<BigInt> {
        if self.first {
            self.first = false;
            return Some(self.g.clone());
        }
        while self.k < self.p {
            let value = self
                .pm1
                .gcd(&self.k)
                .is_one()
                .then(|| self.g.pow_mod(&self.k, &self.p));
            self.k += 2;
            if value.is_some() {
                return value;
            }
        }
        None
    }
}

enum Lift {
    Word {
        p: u64,
        p2: u64,
        pe: u64,
        g: u64,
        t: u64,
        k: u64,
        m: u64,
    },
    Big {
        g: BigInt,
        t: BigInt,
        k: BigInt,
        m: BigInt,
    },
}

impl Lift {
    fn new(p: &BigInt, p2: &BigInt, pe: &BigInt, g: BigInt, t: BigInt) -> Self {
        match (p.to_u64(), p2.to_u64(), pe.to_u64(), g.to_u64(), t.to_u64()) {
            (Some(p), Some(p2), Some(pe), Some(g), Some(t)) => Self::Word {
                p,
                p2,
                pe,
                g,
                t,
                k: 0,
                m: 0,
            },
            _ => Self::Big {
                g,
                t,
                k: BigInt::zero(),
                m: BigInt::zero(),
            },
        }
    }
    fn next(&mut self, p: &BigInt, p2: &BigInt, pe: &BigInt) -> Option<PrimitiveRootValue> {
        match self {
            Self::Word {
                p,
                p2,
                pe,
                g,
                t,
                k,
                m,
            } => {
                while *k < *p2 {
                    if *k != *t && *m < *pe {
                        // For e >= 2: g+k < p² and m <= pe-p², so the
                        // sum is below pe. Counter steps reach p² and pe
                        // exactly; none of these u64 additions can overflow.
                        let value = *g + *k + *m;
                        *m += *p2;
                        return Some(PrimitiveRootValue::Word(value));
                    }
                    *m = 0;
                    *k += *p;
                }
            }
            Self::Big { g, t, k, m } => {
                while *k < *p2 {
                    if k != t && *m < *pe {
                        let value = &*g + &*k + &*m;
                        *m += p2;
                        return Some(PrimitiveRootValue::Big(value));
                    }
                    *m = BigInt::zero();
                    *k += p;
                }
            }
        }
        None
    }
}

/// Primitive roots of p**e (or 2*p**e when doubled), for an odd prime p
/// and positive e. Only the current prime root and lift offsets are retained.
pub struct PrimitiveRootIter {
    primes: PrimeRoots,
    p: BigInt,
    p2: BigInt,
    pe: BigInt,
    e: u32,
    doubled: bool,
    lift: Option<Lift>,
}

impl PrimitiveRootIter {
    pub fn new(p: BigInt, e: u32, doubled: bool) -> Self {
        Self {
            primes: PrimeRoots::new(&p),
            p2: &p * &p,
            pe: num_traits::pow(p.clone(), e as usize),
            p,
            e,
            doubled,
            lift: None,
        }
    }
}

impl Iterator for PrimitiveRootIter {
    type Item = PrimitiveRootValue;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(lift) = &mut self.lift {
                if let Some(value) = lift.next(&self.p, &self.p2, &self.pe) {
                    return Some(if self.doubled {
                        value.doubled(&self.pe)
                    } else {
                        value
                    });
                }
            }
            let g = self.primes.next()?;
            if self.e == 1 {
                let value = match g.to_u64() {
                    Some(n) => PrimitiveRootValue::Word(n),
                    None => PrimitiveRootValue::Big(g),
                };
                return Some(if self.doubled {
                    value.doubled(&self.pe)
                } else {
                    value
                });
            }
            let ginv = crate::util::pow_mod(&g, &(2 - &self.p), &self.p2).unwrap_or_default();
            let t = (&g - ginv).mod_floor(&self.p2);
            self.lift = Some(Lift::new(&self.p, &self.p2, &self.pe, g, t));
        }
    }
}

#[cfg(test)]
#[path = "primitive_iter/tests.rs"]
mod tests;
