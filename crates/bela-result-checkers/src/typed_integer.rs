//! Exact checks for the bounded positive-integer typed operations. No calls to
//! the number-theory producers; all witnesses come from a bounded enumeration.
use crate::{Verdict, local};
use num_integer::Integer;
use num_rational::BigRational as Q;
use std::sync::OnceLock;
use bela_core::Expr;

#[derive(Clone, Copy, Debug)]
pub enum IntegerClaim {
    NextPrime,
    PrevPrime,
    Prime,
    PrimePi,
    Primorial,
    ModInverse,
    Multiplicity,
    Lcm,
    DivisorCount,
    Trailing,
    Mobius,
    ReducedTotient,
    Totient,
}

fn primes() -> &'static [u32] {
    static PRIMES: OnceLock<Vec<u32>> = OnceLock::new();
    PRIMES.get_or_init(|| {
        // The 256th prime is below this ceiling; never search beyond it.
        let mut composite = [false; 2049];
        for p in 2..=45 {
            if !composite[p] {
                for n in (p * p..composite.len()).step_by(p) {
                    composite[n] = true;
                }
            }
        }
        (2..=2048).filter(|&n| !composite[n as usize]).collect()
    })
}

fn small(e: &Expr) -> Option<u32> {
    let n = e.as_number()?.as_integer()?.to_i64()?;
    (1..=256).contains(&n).then_some(n as u32)
}

fn valuation(p: u32, mut n: u32) -> u32 {
    let mut exponent = 0;
    while n % p == 0 {
        exponent += 1;
        n /= p;
    }
    exponent
}

fn expected(op: IntegerClaim, args: &[&Expr]) -> Option<Q> {
    use IntegerClaim::*;
    let value = match (op, args) {
        (NextPrime, [a]) => {
            let a = small(a)?;
            *primes().iter().find(|&&p| p > a)?
        }
        (PrevPrime, [a]) => {
            let a = small(a)?;
            *primes().iter().rev().find(|&&p| p < a)?
        }
        (Prime, [a]) => *primes().get(small(a)? as usize - 1)?,
        (PrimePi, [a]) => {
            let a = small(a)?;
            primes().partition_point(|&p| p <= a) as u32
        }
        (Primorial, [a]) => {
            let a = small(a)?;
            // Bound the exact result to the typed output fragment.
            if a > 32 {
                return None;
            }
            return Some(
                primes()[..a as usize]
                    .iter()
                    .map(|&p| Q::from_integer(p.into()))
                    .product(),
            );
        }
        (ModInverse, [a, m]) => {
            let (a, m) = (small(a)?, small(m)?);
            (1..m).find(|&u| a * u % m == 1)?
        }
        (Multiplicity, [p, a]) => {
            let (p, a) = (small(p)?, small(a)?);
            if p == 1 {
                return None;
            }
            valuation(p, a)
        }
        (Lcm, [a, b]) => {
            let (a, b) = (small(a)?, small(b)?);
            (a..=a * b).step_by(a as usize).find(|k| k % b == 0)?
        }
        (DivisorCount, [a]) => {
            let a = small(a)?;
            (1..=a).filter(|p| a % p == 0).count() as u32
        }
        (Trailing, [a]) => valuation(2, small(a)?),
        (Mobius, [a]) => {
            let a = small(a)?;
            let mut sign = 1i32;
            for &p in primes().iter().take_while(|&&p| p <= a) {
                match valuation(p, a) {
                    0 => (),
                    1 => sign = -sign,
                    _ => {
                        sign = 0;
                        break;
                    }
                }
            }
            return Some(Q::from_integer(sign.into()));
        }
        (ReducedTotient, [a]) => {
            // Carmichael exponent: lcm over the exact orders of all units.
            let a = small(a)?;
            if a == 1 {
                return Some(Q::from_integer(1.into()));
            }
            let mut exponent = 1;
            for u in (1..a).filter(|u| u.gcd(&a) == 1) {
                let mut power = 1;
                let order = (1..a).find(|_| {
                    power = power * u % a;
                    power == 1
                })?;
                exponent = exponent.lcm(&order);
            }
            exponent
        }
        (Totient, [a]) => {
            let a = small(a)?;
            (1..=a).filter(|u| u.gcd(&a) == 1).count() as u32
        }
        _ => return None,
    };
    Some(Q::from_integer(value.into()))
}

pub fn check_typed_integer(op: IntegerClaim, args: &[&Expr], claim: &Expr) -> Verdict {
    let unknown = Verdict::Unknown {
        reason: "unsupported bounded positive integer claim",
    };
    if args.iter().any(|a| !claim.same_context(a)) {
        return unknown;
    }
    let Some(actual) = local::rational(claim).filter(Q::is_integer) else {
        return unknown;
    };
    let Some(wanted) = expected(op, args) else {
        return unknown;
    };
    local::equal(claim, wanted, actual, "exact bounded integer enumeration")
}

#[cfg(test)]
#[path = "typed_integer/tests.rs"]
mod tests;
