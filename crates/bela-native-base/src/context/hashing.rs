//! Native runtime hashing of structured domains and coefficient values.
//! Hash integers are runtime-local, just as Python type hashes are process-local.
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{Signed, ToPrimitive, Zero};
use std::hash::{Hash, Hasher};

pub fn structured<T: Hash>(value: &T) -> i64 {
    let mut state = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut state);
    let hash = state.finish() as i64;
    if hash == -1 { -2 } else { hash }
}

/// The typed domain codec's hash, including its backend-kind discriminator.
/// Keep native parent/hash-container keys in the same domain as typed views.

/// Python-compatible rational numeric hashing, including integer equality.
pub fn rational(value: &num_rational::BigRational) -> i64 {
    let modulus = BigInt::from((1_i64 << 61) - 1);
    let denominator = value.denom().mod_floor(&modulus);
    let magnitude = if denominator.is_zero() {
        314159
    } else {
        let inverse = denominator.modpow(&(&modulus - 2), &modulus);
        (value.numer().abs().mod_floor(&modulus) * inverse)
            .mod_floor(&modulus)
            .to_i64()
            .expect("hash residue fits i64")
    };
    let hash = if value.is_negative() {
        -magnitude
    } else {
        magnitude
    };
    if hash == -1 { -2 } else { hash }
}

pub fn binary_float(sign: u8, mantissa: &BigInt, exponent_mod: i64, bits: i64) -> i64 {
    if mantissa.is_zero() {
        return match bits {
            -2 => 314159,
            -3 => -314159,
            -1 => 0,
            _ => 0,
        };
    }
    let modulus = BigInt::from((1_i64 << 61) - 1);
    let power = BigInt::from(2).modpow(&BigInt::from(exponent_mod), &modulus);
    let magnitude = (mantissa.mod_floor(&modulus) * power)
        .mod_floor(&modulus)
        .to_i64()
        .expect("hash residue fits i64");
    let hash = if sign != 0 { -magnitude } else { magnitude };
    if hash == -1 { -2 } else { hash }
}

pub fn float(value: f64) -> i64 {
    if value.is_infinite() {
        return if value.is_sign_negative() {
            -314159
        } else {
            314159
        };
    }
    if value.is_nan() {
        return structured(&value.to_bits());
    }
    rational(&num_rational::BigRational::from_float(value).expect("finite float"))
}
