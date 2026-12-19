//! Builtin Python float kernels, independent of symbolic Float arithmetic.
use super::decimal::float_fraction;
use crate::{Error, Result};
use num_bigint::BigInt;
use num_traits::ToPrimitive as _;
use std::cmp::Ordering;

pub fn from_integer(n: &BigInt) -> Result<f64> {
    n.to_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| Error::Overflow("int too large to convert to float".into()))
}
/// Exact mixed comparison; unlike arithmetic it never narrows a large integer.
pub fn compare_integer(n: f64, m: &BigInt) -> Option<Ordering> {
    if n.is_nan() {
        return None;
    }
    if n == f64::INFINITY {
        return Some(Ordering::Greater);
    }
    if n == f64::NEG_INFINITY {
        return Some(Ordering::Less);
    }
    if m.bits() <= 53 {
        return n.partial_cmp(&m.to_f64().expect("small integer"));
    }
    let (a, b) = float_fraction(n).expect("finite float");
    Some(a.cmp(&(m * b)))
}
#[derive(Clone, Copy, Debug)]
pub enum Operation {
    Add,
    Sub,
    Mul,
    TrueDiv,
    FloorDiv,
    Mod,
    Divmod,
}
#[derive(Clone, Copy, Debug)]
pub enum Output {
    Scalar(f64),
    Pair(f64, f64),
}
fn zero(message: &str) -> Error {
    Error::ZeroDivision(crate::cpython::zero_division_message_for(
        crate::cpython::minor(),
        message,
    ))
}
/// Python's quotient/remainder adjustment and nearest-integral quotient snap.
/// The remainder follows the divisor's sign, including signed zero.
fn quotient_remainder(a: f64, b: f64) -> (f64, f64) {
    let mut r = a % b;
    let mut q = (a - r) / b;
    if r != 0.0 {
        if (b < 0.0) != (r < 0.0) {
            r += b;
            q -= 1.0;
        }
    } else {
        r = 0.0f64.copysign(b);
    }
    let q = if q != 0.0 {
        let floor = q.floor();
        if q - floor > 0.5 { floor + 1.0 } else { floor }
    } else {
        0.0f64.copysign(a / b)
    };
    (q, r)
}
pub fn binary(op: Operation, a: f64, b: f64) -> Result<Output> {
    use Operation::*;
    Ok(match op {
        Add => Output::Scalar(a + b),
        Sub => Output::Scalar(a - b),
        Mul => Output::Scalar(a * b),
        TrueDiv => {
            if b == 0.0 {
                return Err(zero("float division by zero"));
            }
            Output::Scalar(a / b)
        }
        FloorDiv | Mod | Divmod => {
            if b == 0.0 {
                return Err(zero(match op {
                    FloorDiv => "float floor division by zero",
                    Mod => "float modulo by zero",
                    _ => "float divmod()",
                }));
            }
            let (q, r) = quotient_remainder(a, b);
            match op {
                FloorDiv => Output::Scalar(q),
                Mod => Output::Scalar(r),
                _ => Output::Pair(q, r),
            }
        }
    })
}

#[cfg(test)]
#[path = "python_float/tests.rs"]
mod tests;
