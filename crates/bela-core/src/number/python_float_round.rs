//! Decimal rounding of builtin floats via their exact binary value.
use super::decimal::float_fraction;
use crate::{Error, Result};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

pub enum Rounded {
    Integer(BigInt),
    Float(f64),
}
fn nearest_even(a: BigInt, b: BigInt) -> BigInt {
    let (q, r) = a.div_mod_floor(&b);
    let twice = r * 2;
    if twice > b || twice == b && q.is_odd() {
        q + 1
    } else {
        q
    }
}
pub fn round(n: f64, digits: Option<&BigInt>) -> Result<Rounded> {
    let Some(digits) = digits else {
        let (a, b) = float_fraction(n).ok_or_else(|| {
            if n.is_nan() {
                Error::InvalidArgument("cannot convert float NaN to integer".into())
            } else {
                Error::Overflow("cannot convert float infinity to integer".into())
            }
        })?;
        return Ok(Rounded::Integer(nearest_even(a, b)));
    };
    if !n.is_finite() || n == 0.0 || *digits > BigInt::from(323) {
        return Ok(Rounded::Float(n));
    }
    if *digits < BigInt::from(-308) {
        return Ok(Rounded::Float(0.0f64.copysign(n)));
    }
    let digits = digits.to_i32().expect("bounded digits");
    let scale = BigInt::from(10).pow(digits.unsigned_abs());
    let (a, b) = float_fraction(n).expect("finite float");
    let q = if digits >= 0 {
        nearest_even(a * &scale, b)
    } else {
        nearest_even(a, b * &scale)
    };
    if q.is_zero() {
        return Ok(Rounded::Float(0.0f64.copysign(n)));
    }
    // Correctly rounded decimal-to-binary conversion avoids a second rounded
    // multiply/divide (notably round(2.675, 2) and extreme exponents).
    let result = format!("{q}e{}", -digits)
        .parse::<f64>()
        .expect("valid decimal");
    if result.is_infinite() {
        return Err(Error::Overflow(
            "rounded value too large to represent".into(),
        ));
    }
    Ok(Rounded::Float(result))
}
/// Python float.hex(), independent of the decimal formatter and symbolic Float.
pub fn hex(n: f64) -> String {
    if n.is_nan() {
        return "nan".into();
    }
    if n.is_infinite() {
        return if n.is_sign_negative() { "-inf" } else { "inf" }.into();
    }
    let sign = if n.is_sign_negative() { "-" } else { "" };
    if n == 0.0 {
        return format!("{sign}0x0.0p+0");
    }
    let bits = n.to_bits();
    let fraction = bits & ((1 << 52) - 1);
    let exponent = i32::try_from((bits >> 52) & 0x7ff).expect("binary64 exponent fits i32");
    if exponent == 0 {
        format!("{sign}0x0.{fraction:013x}p-1022")
    } else {
        format!("{sign}0x1.{fraction:013x}p{:+}", exponent - 1023)
    }
}

#[cfg(test)]
#[path = "python_float_round/tests.rs"]
mod tests;
