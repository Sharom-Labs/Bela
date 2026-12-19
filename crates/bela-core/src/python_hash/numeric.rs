//! CPython numeric hashes, shared across exact numbers and mpfs.

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};

use crate::Number;
use bela_ntheory::util::PowMod as _;

// CPython's 64-bit numeric hash modulus, shared by ints, rationals and mpfs.
const MODULUS: u64 = (1 << 61) - 1;

fn mulmod(a: u64, b: u64) -> u64 {
    ((u128::from(a) * u128::from(b)) % u128::from(MODULUS)) as u64
}

fn powmod(mut base: u64, mut exp: u64) -> u64 {
    let mut acc = 1;
    base %= MODULUS;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mulmod(acc, base);
        }
        base = mulmod(base, base);
        exp >>= 1;
    }
    acc
}

fn finish(negative: bool, value: u64) -> u64 {
    let value = if negative {
        -(value as i64)
    } else {
        value as i64
    };
    (if value == -1 { -2 } else { value }) as u64
}

/// [`numeric_hash`] of a machine-size fraction `p/q`, without big integers.
fn small_fraction_hash(p: i64, q: u64) -> u64 {
    let denominator = q % MODULUS;
    let value = if denominator == 0 {
        314159 // sys.hash_info.inf
    } else if denominator == 1 {
        p.unsigned_abs() % MODULUS
    } else {
        mulmod(p.unsigned_abs() % MODULUS, powmod(denominator, MODULUS - 2))
    };
    finish(p < 0, value)
}

pub fn numeric_hash(number: &Number) -> u64 {
    let small = match number {
        Number::Integer(i) => i.to_i64().map(|p| (p, 1)),
        Number::Rational(r) => r
            .numer()
            .to_i64()
            .zip(r.denom().to_i64().and_then(|q| u64::try_from(q).ok())),
        _ => None,
    };
    if let Some((p, q)) = small {
        return small_fraction_hash(p, q);
    }
    let modulus = BigInt::from(MODULUS);
    let residue = |x: BigInt| (x.abs() % &modulus).to_u64().expect("hash residue");
    let (negative, value) = match number {
        Number::Float(f) => {
            let m = f.mpf();
            // 2**61 == 1 modulo the hash modulus. This also handles very
            // large binary exponents without allocating their exact rationals.
            let power = BigInt::from(2).pow_mod(&BigInt::from(m.exp.rem_euclid(61)), &modulus);
            (m.sign != 0, residue((&m.man % &modulus) * power))
        }
        _ => {
            let (p, q) = number.as_fraction().expect("exact number");
            let p = p.to_big();
            let q = q.to_big();
            let denominator = residue(q);
            let value = if denominator == 0 {
                314159 // sys.hash_info.inf
            } else {
                let inverse =
                    BigInt::from(denominator).pow_mod(&BigInt::from(MODULUS - 2), &modulus);
                residue(p.abs() * inverse)
            };
            (p.is_negative(), value)
        }
    };
    finish(negative, value)
}

#[cfg(test)]
#[path = "numeric/tests.rs"]
mod tests;
