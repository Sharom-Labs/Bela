//! Builtin integer power and modular inversion, distinct from symbolic Pow.
use crate::{Error, Result};
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub enum Output {
    Integer(BigInt),
    Float(f64),
}

pub fn power(a: &BigInt, b: &BigInt, modulus: Option<&BigInt>) -> Result<Output> {
    if let Some(m) = modulus {
        if m.is_zero() {
            return Err(Error::InvalidArgument(
                "pow() 3rd argument cannot be 0".into(),
            ));
        }
        if m.abs().is_one() {
            return Ok(Output::Integer(BigInt::zero()));
        }
        let result = if b.is_negative() {
            let inverse = a.modinv(m).ok_or_else(|| {
                Error::InvalidArgument("base is not invertible for the given modulus".into())
            })?;
            inverse.modpow(&(-b), m)
        } else {
            a.modpow(b, m)
        };
        return Ok(Output::Integer(result));
    }
    if b.is_negative() {
        // CPython converts both integers before float power. Conversion errors
        // therefore precede zero-base errors, even for an underflowing ratio.
        let a = super::python_float::from_integer(a)?;
        let b = super::python_float::from_integer(b)?;
        return match super::python_float_power::power(a, b)? {
            super::python_float_power::Output::Float(n) => Ok(Output::Float(n)),
            super::python_float_power::Output::Complex(_) => {
                unreachable!("converted integer exponent cannot be fractional")
            }
        };
    }
    if b.is_zero() {
        return Ok(Output::Integer(BigInt::one()));
    }
    if a.is_zero() || a.is_one() {
        return Ok(Output::Integer(a.clone()));
    }
    if a == &BigInt::from(-1) {
        return Ok(Output::Integer(if b.is_odd() {
            (-1).into()
        } else {
            1.into()
        }));
    }
    let exponent = b
        .to_u32()
        .filter(|n| u64::from(*n) <= super::MAX_EXACT_EXPONENT)
        .ok_or_else(|| {
            Error::Unsupported(
                "builtin integer power exceeds the engine exact-exponent budget".into(),
            )
        })?;
    Ok(Output::Integer(a.pow(exponent)))
}

#[cfg(test)]
#[path = "python_int_power/tests.rs"]
mod tests;
