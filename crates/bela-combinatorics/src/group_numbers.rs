//! Number-theoretic facts about group orders (SymPy's `group_numbers`):
//! whether every group of order `n` is nilpotent, abelian or cyclic, and
//! the number of groups of order `n` where it is known.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};
use bela_ntheory::factorint;

use crate::{Error, Result};

fn check(n: &BigInt) -> Result<()> {
    if n.sign() != num_bigint::Sign::Plus {
        return Err(Error::value(format!(
            "n must be a positive integer, not {n}"
        )));
    }
    Ok(())
}

/// `_is_nilpotent_number(factors)`: no `q^k = 1 (mod p)` for `k <= e`.
fn nilpotent_factors(factors: &[(BigInt, u32)]) -> bool {
    for (p, _) in factors {
        for (q, e) in factors {
            let mut m = BigInt::one();
            for _ in 0..*e {
                m = (m * q).mod_floor(p);
                if m.is_one() {
                    return false;
                }
            }
        }
    }
    true
}

pub fn is_nilpotent_number(n: &BigInt) -> Result<bool> {
    check(n)?;
    Ok(nilpotent_factors(&factorint(n)))
}

pub fn is_abelian_number(n: &BigInt) -> Result<bool> {
    check(n)?;
    let f = factorint(n);
    Ok(f.iter().all(|e| e.1 < 3) && nilpotent_factors(&f))
}

pub fn is_cyclic_number(n: &BigInt) -> Result<bool> {
    check(n)?;
    let f = factorint(n);
    Ok(f.iter().all(|e| e.1 == 1) && nilpotent_factors(&f))
}

/// `_holder_formula(prime_factors)`: the number of groups of squarefree
/// order with these prime factors (Holder).
pub fn holder_formula(primes: &[BigInt]) -> BigInt {
    let mut primes = primes.to_vec();
    primes.sort();
    primes.dedup();
    let one = |q: &BigInt, p: &BigInt| q.mod_floor(p).is_one();
    let f: Vec<BigInt> = primes
        .iter()
        .filter(|p| primes.iter().all(|q| !one(q, p)))
        .cloned()
        .collect();
    let m: Vec<BigInt> = primes.iter().filter(|p| !f.contains(p)).cloned().collect();
    let mut s = BigInt::zero();
    for mask in 0u64..(1u64 << m.len()) {
        let ps: Vec<&BigInt> = (0..m.len())
            .filter(|i| mask >> i & 1 == 1)
            .map(|i| &m[i])
            .collect();
        let mut prod = BigInt::one();
        for (i, p) in m.iter().enumerate() {
            if mask >> i & 1 == 1 {
                continue;
            }
            let c = f
                .iter()
                .chain(ps.iter().copied())
                .filter(|q| one(q, p))
                .count();
            prod *= (p.pow(c as u32) - 1u32) / (p - 1u32);
            if prod.is_zero() {
                break;
            }
        }
        s += prod;
    }
    s
}

fn gcd(a: &BigInt, b: u32) -> BigInt {
    a.gcd(&BigInt::from(b))
}

/// `groups_count(n)`.
pub fn groups_count(n: &BigInt) -> Result<BigInt> {
    check(n)?;
    let factors = factorint(n);
    if factors.len() == 1 {
        let (p, e) = (&factors[0].0, factors[0].1 as usize);
        const A000679: [u64; 11] = [1, 1, 2, 5, 14, 51, 267, 2328, 56092, 10494213, 49487367289];
        const A090091: [u64; 10] = [1, 1, 2, 5, 15, 67, 504, 9310, 1396077, 5937876645];
        if *p == BigInt::from(2) && e < A000679.len() {
            return Ok(A000679[e].into());
        }
        if *p == BigInt::from(3) && e < A090091.len() {
            return Ok(A090091[e].into());
        }
        let pm1 = p - 1u32;
        match e {
            0..=2 => return Ok(e.into()),
            3 => return Ok(5.into()),
            4 => return Ok(15.into()),
            5 => return Ok(61 + p * 2 + gcd(&pm1, 3) * 2 + gcd(&pm1, 4)),
            6 => {
                return Ok(p.pow(2) * 3
                    + p * 39
                    + 344
                    + gcd(&pm1, 3) * 24
                    + gcd(&pm1, 4) * 11
                    + gcd(&pm1, 5) * 2);
            }
            7 => {
                if *p == BigInt::from(5) {
                    return Ok(34297.into());
                }
                return Ok(p.pow(5) * 3
                    + p.pow(4) * 12
                    + p.pow(3) * 44
                    + p.pow(2) * 170
                    + p * 707
                    + 2455
                    + (p.pow(2) * 4 + p * 44 + 291) * gcd(&pm1, 3)
                    + (p.pow(2) + p * 19 + 135) * gcd(&pm1, 4)
                    + (p * 3 + 31) * gcd(&pm1, 5)
                    + gcd(&pm1, 7) * 4
                    + gcd(&pm1, 8) * 5
                    + gcd(&pm1, 9));
            }
            _ => {}
        }
    }
    if factors.iter().any(|f| f.1 > 1) {
        const SMALL: [(u64, u64); 25] = [
            (12, 5),
            (18, 5),
            (20, 5),
            (24, 15),
            (28, 4),
            (36, 14),
            (40, 14),
            (44, 4),
            (45, 2),
            (48, 52),
            (50, 5),
            (52, 5),
            (54, 15),
            (56, 13),
            (60, 13),
            (63, 4),
            (68, 5),
            (72, 50),
            (75, 3),
            (76, 4),
            (80, 52),
            (84, 15),
            (88, 12),
            (90, 10),
            (92, 4),
        ];
        if let Some(v) = n.to_u64().and_then(|n| SMALL.iter().find(|e| e.0 == n)) {
            return Ok(v.1.into());
        }
        return Err(Error::value(
            "Number of groups of order n is unknown or not implemented",
        ));
    }
    if factors.len() == 2 {
        let (p, q) = (&factors[0].0, &factors[1].0);
        let (p, q) = if p < q { (p, q) } else { (q, p) };
        return Ok(if q.mod_floor(p).is_one() { 2 } else { 1 }.into());
    }
    let primes: Vec<BigInt> = factors.into_iter().map(|f| f.0).collect();
    Ok(holder_formula(&primes))
}
