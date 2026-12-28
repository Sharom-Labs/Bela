//! Symbolic integer conversion policy, independent of the host object system.
//!
//! Frontends supply numeric metadata and dispatch operations; the engine owns
//! precision refinement, exact-value checks and truncation decisions.

use std::cmp::Ordering;

use num_bigint::BigInt;
use num_traits::{Signed, Zero};

#[derive(Clone, Copy)]
pub enum NumericFlag {
    Number,
    NumberClass,
    Comparable,
    Integer,
    Float,
}

#[derive(Clone, Copy)]
pub enum IntegerRelation {
    Greater,
    Less,
}

#[derive(Clone, Copy)]
pub enum Nonfinite {
    Nan,
    PositiveInfinity,
    NegativeInfinity,
}

pub enum ConversionError {
    Symbols,
    NonComparable,
    Complex,
    Nonfinite(String),
    Inaccurate,
}

impl ConversionError {
    pub fn message(self) -> String {
        match self {
            Self::Symbols => "Cannot convert symbols to int".into(),
            Self::NonComparable => "Cannot convert non-comparable expression to int".into(),
            Self::Complex => "Cannot convert complex to int".into(),
            Self::Nonfinite(value) => format!("Cannot convert {value} to int"),
            Self::Inaccurate => "cannot compute int value accurately".into(),
        }
    }
}

/// Object-protocol transport. Implementations must propagate callback errors;
/// no frontend decides precision, performs truncation or repairs a result.
pub trait IntegerConversionHost {
    type Value;
    type Error;

    fn input(&self) -> &Self::Value;
    fn rational_input(&self) -> Result<Option<(BigInt, BigInt)>, Self::Error>;
    fn flag(&self, value: &Self::Value, flag: NumericFlag) -> Result<bool, Self::Error>;
    fn round(&self, digits: i64) -> Result<Self::Value, Self::Error>;
    fn integer(&self, value: &Self::Value) -> Result<BigInt, Self::Error>;
    fn float_fraction(&self, value: &Self::Value) -> Result<(BigInt, BigInt), Self::Error>;
    fn is_special(&self, value: &Self::Value, kind: Nonfinite) -> Result<bool, Self::Error>;
    fn display(&self, value: &Self::Value) -> Result<String, Self::Error>;
    fn compare_integer(
        &self,
        integer: &BigInt,
        relation: IntegerRelation,
    ) -> Result<bool, Self::Error>;
    fn equals_integer(&self, integer: &BigInt) -> Result<Option<bool>, Self::Error>;
    /// Whether the input is proved to be zero, though no digit of it is known.
    fn proved_zero(&self) -> bool {
        false
    }
    /// The floor of a positive input, or the ceiling of a negative one, by
    /// more digits than its comparison with an integer takes.
    fn rounded_toward_zero(&self, _positive: bool) -> Option<BigInt> {
        None
    }
    fn error(&self, error: ConversionError) -> Self::Error;
}

fn integer_valued<H: IntegerConversionHost>(host: &H, value: &H::Value) -> Result<bool, H::Error> {
    if host.flag(value, NumericFlag::Integer)? {
        return Ok(true);
    }
    if host.flag(value, NumericFlag::Float)? {
        let integer = host.integer(value)?;
        let (numerator, denominator) = host.float_fraction(value)?;
        return Ok(numerator == integer * denominator);
    }
    Ok(false)
}

/// The integer part of a number next to the nonzero integer `n`, by its order
/// relative to `n`.
pub fn truncated(n: BigInt, order: Ordering) -> BigInt {
    match order {
        Ordering::Less if n.is_positive() => n - 1,
        Ordering::Greater if n.is_negative() => n + 1,
        _ => n,
    }
}

/// Truncate a symbolic numeric expression using the compatible host protocol.
/// #28307 refines an integral two-decimal approximation before deciding the
/// integer value: coarse rounding alone can lose the last digit of huge values.
pub fn integer_from_protocol<H: IntegerConversionHost>(host: &H) -> Result<BigInt, H::Error> {
    if let Some((numerator, denominator)) = host.rational_input()? {
        return Ok(numerator / denominator);
    }
    if !host.flag(host.input(), NumericFlag::Number)? {
        return Err(host.error(ConversionError::Symbols));
    }
    if !host.flag(host.input(), NumericFlag::Comparable)? {
        if host.proved_zero() {
            return Ok(BigInt::zero());
        }
        return Err(host.error(ConversionError::NonComparable));
    }
    let mut rounded = host.round(2)?;
    if !host.flag(&rounded, NumericFlag::NumberClass)? {
        return Err(host.error(ConversionError::Complex));
    }
    for kind in [
        Nonfinite::Nan,
        Nonfinite::PositiveInfinity,
        Nonfinite::NegativeInfinity,
    ] {
        if host.is_special(&rounded, kind)? {
            return Err(host.error(ConversionError::Nonfinite(host.display(&rounded)?)));
        }
    }
    let mut integer = host.integer(&rounded)?;
    if integer.is_zero() {
        return Ok(integer);
    }
    if integer_valued(host, &rounded)? {
        rounded = host.round(15)?;
        integer = host.integer(&rounded)?;
    }
    if !integer_valued(host, &rounded)? {
        return Ok(integer);
    }
    if host.compare_integer(&integer, IntegerRelation::Greater)? {
        return Ok(truncated(integer, Ordering::Greater));
    }
    if host.compare_integer(&integer, IntegerRelation::Less)? {
        return Ok(truncated(integer, Ordering::Less));
    }
    if host.equals_integer(&integer)? == Some(true) {
        return Ok(integer);
    }
    host.rounded_toward_zero(integer.is_positive())
        .ok_or_else(|| host.error(ConversionError::Inaccurate))
}

#[cfg(test)]
#[path = "integer_conversion/tests.rs"]
mod tests;
