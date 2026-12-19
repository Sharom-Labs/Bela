//! `motzkin`'s static helpers: `is_motzkin`, `find_motzkin_numbers_in_range`
//! and `find_first_n_motzkins`, over plain integers.

use num_bigint::BigInt;
use num_traits::ToPrimitive;
use bela_core::comb_count as count;
use bela_core::{Error, Integer, Number};

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

const POSITIVE: &str = "The provided number must be a positive integer";
const RANGE: &str = "The provided range is not valid. This condition should satisfy x <= y";

fn value_error(message: &str) -> NativeError {
    NativeError::Core(Error::InvalidArgument(message.into()))
}

/// SymPy's `as_int(v)`: an integer, not a float or a rational.
fn as_int(ctx: &Ctx<'_>, v: &Value) -> Option<i64> {
    match v {
        Value::Int(_) => ctx.index(v, "n").ok(),
        Value::Expr(e) if matches!(e.as_number(), Some(Number::Integer(_))) => {
            ctx.index(v, "n").ok()
        }
        _ => None,
    }
}

/// A bound of the range: the integers in `[x, y]` are those from the
/// ceiling of `x` to the floor of `y` (either may be a float).
fn bound(ctx: &Ctx<'_>, v: &Value, up: bool) -> Result<i64> {
    match v {
        Value::Float(f) if f.is_finite() => {
            let r = if up { f.ceil() } else { f.floor() };
            r.to_i64().ok_or_else(|| value_error(RANGE))
        }
        Value::Bool(b) => Ok(i64::from(*b)),
        v => as_int(ctx, v).ok_or_else(|| value_error(RANGE)),
    }
}

fn ints(values: Vec<BigInt>) -> Value {
    Value::List(
        values
            .into_iter()
            .map(|b| Value::Int(Integer::from(b)))
            .collect(),
    )
}

/// `motzkin.is_motzkin(n)`: whether the integer `n` is a Motzkin number
/// (`False` for anything that is not an integer).
pub static IS_MOTZKIN: Op = Op::method(
    "motzkin.is_motzkin",
    "sympy.functions.combinatorial.numbers.motzkin.is_motzkin",
    "motzkin",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        Ok(Value::Bool(
            as_int(ctx, &a.value(0)).is_some_and(|n| count::is_motzkin(&BigInt::from(n))),
        ))
    },
)
.staticmethod();

/// `motzkin.find_motzkin_numbers_in_range(x, y)`: the Motzkin numbers in
/// `[x, y]`, for `0 <= x <= y`.
pub static FIND_MOTZKIN_NUMBERS_IN_RANGE: Op = Op::method(
    "motzkin.find_motzkin_numbers_in_range",
    "sympy.functions.combinatorial.numbers.motzkin.find_motzkin_numbers_in_range",
    "motzkin",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let x = bound(ctx, &a.value(0), true)?;
        let y = bound(ctx, &a.value(1), false)?;
        if x < 0 || matches!(a.value(0), Value::Float(f) if f < 0.0) || x > y {
            return Err(value_error(RANGE));
        }
        Ok(ints(count::motzkin_numbers_in_range(
            &BigInt::from(x),
            &BigInt::from(y),
        )))
    },
)
.staticmethod();

/// `motzkin.find_first_n_motzkins(n)`: `[1]` for zero, else the first
/// `max(n, 2)` Motzkin numbers.
pub static FIND_FIRST_N_MOTZKINS: Op = Op::method(
    "motzkin.find_first_n_motzkins",
    "sympy.functions.combinatorial.numbers.motzkin.find_first_n_motzkins",
    "motzkin",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))
            .filter(|n| *n >= 0)
            .ok_or_else(|| value_error(POSITIVE))?;
        Ok(if n == 0 {
            Value::List(vec![Value::int(1)])
        } else {
            ints(count::motzkin_numbers((n - 1).max(1) as u64))
        })
    },
)
.staticmethod();
