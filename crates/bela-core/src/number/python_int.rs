//! Exact builtin integer arithmetic, independent of symbolic Integer protocols.
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{ToPrimitive, Zero};

/// CPython numeric hash, shared with the engine's SAT set-order kernels.
pub fn hash(n: &BigInt) -> i64 {
    crate::python_hash::numeric_hash(&crate::Number::Integer(crate::Integer::from_big(n.clone())))
        as i64
}

/// Round the exact ratio once, including subnormals and signed zero. Neither
/// operand is narrowed to a float before division. `new_raw` preserves the
/// denominator sign even when the numerator is zero.
pub fn true_divide(a: &BigInt, b: &BigInt) -> crate::Result<f64> {
    if b.is_zero() {
        return Err(crate::Error::ZeroDivision("division by zero".into()));
    }
    let ratio = num_rational::BigRational::new_raw(a.clone(), b.clone());
    let result = ratio
        .to_f64()
        .expect("nonzero denominator gives a real ratio");
    if !result.is_finite() {
        return Err(crate::Error::Overflow(
            "integer division result too large for a float".into(),
        ));
    }
    Ok(result)
}

/// Decimal rounding of an integer; ties choose an even multiple of 10^k.
/// Bound huge negative digit counts before allocating a decimal power.
pub fn round(n: &BigInt, digits: &BigInt) -> BigInt {
    if digits >= &BigInt::from(0) || n.is_zero() {
        return n.clone();
    }
    let places = -digits;
    if places > BigInt::from(n.bits().div_ceil(3)) {
        return BigInt::from(0);
    }
    let factor = num_traits::pow(
        BigInt::from(10),
        places.to_usize().expect("bounded decimal exponent"),
    );
    let (mut quotient, remainder) = n.div_mod_floor(&factor);
    let twice = remainder << 1;
    if twice > factor || (twice == factor && quotient.is_odd()) {
        quotient += 1;
    }
    quotient * factor
}

#[derive(Clone, Copy)]
pub enum Shift {
    Left,
    Right,
}

pub fn shift(op: Shift, a: &BigInt, count: &BigInt) -> crate::Result<BigInt> {
    if count < &BigInt::from(0) {
        return Err(crate::Error::InvalidArgument("negative shift count".into()));
    }
    if a.is_zero() {
        return Ok(a.clone());
    }
    if matches!(op, Shift::Right) {
        if count >= &BigInt::from(a.bits()) {
            return Ok(if a < &BigInt::from(0) {
                (-1).into()
            } else {
                0.into()
            });
        }
        return Ok(a
            >> count
                .to_usize()
                .expect("shift bounded by stored integer bits"));
    }
    // CPython rejects counts outside int64 before allocating. Its integer
    // allocation limit also rules out INT64_MAX for every nonzero operand.
    if count >= &BigInt::from(i64::MAX) {
        return Err(crate::Error::Overflow("too many digits in integer".into()));
    }
    let count = count
        .to_usize()
        .filter(|n| (*n as u128) <= super::MAX_EXACT_EXPONENT.into())
        .ok_or_else(|| {
            crate::Error::Unsupported(
                "builtin integer left shift exceeds the engine exact-shift budget".into(),
            )
        })?;
    Ok(a << count)
}

#[derive(Clone, Copy)]
pub enum Division {
    Floor,
    Remainder,
    Both,
}

/// Floor quotient and divisor-signed remainder, not Rust's truncating division.
pub fn divide(op: Division, a: &BigInt, b: &BigInt) -> crate::Result<(BigInt, BigInt)> {
    if b.is_zero() {
        let message = if matches!(op, Division::Remainder) {
            "integer modulo by zero"
        } else {
            "integer division or modulo by zero"
        };
        return Err(crate::Error::ZeroDivision(
            crate::cpython::zero_division_message_for(crate::cpython::minor(), message),
        ));
    }
    Ok(a.div_mod_floor(b))
}

#[derive(Clone, Copy)]
pub enum Operation {
    Add,
    Subtract,
    Multiply,
    And,
    Or,
    Xor,
}
impl Operation {
    pub fn bitwise(self) -> bool {
        matches!(self, Self::And | Self::Or | Self::Xor)
    }
}
pub fn binary(op: Operation, a: &BigInt, b: &BigInt) -> BigInt {
    match op {
        Operation::Add => a + b,
        Operation::Subtract => a - b,
        Operation::Multiply => a * b,
        Operation::And => a & b,
        Operation::Or => a | b,
        Operation::Xor => a ^ b,
    }
}

#[cfg(test)]
#[path = "python_int/tests.rs"]
mod tests;
