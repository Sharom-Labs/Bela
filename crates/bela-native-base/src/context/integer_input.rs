//! Mechanical strict integer conversion shared by existing operation owners.
use crate::{Ctx, NativeError, Result, Value};
use num_bigint::BigInt;
use bela_core::{Error, Number};

pub fn value_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

pub fn not_an_integer(ctx: &Ctx<'_>, v: &Value) -> NativeError {
    match ctx.host.to_str(v) {
        Ok(s) => value_error(format!("{s} is not an integer")),
        Err(e) => e,
    }
}

/// SymPy's `as_int(n)` (strict): an `int`, or an object with
/// `__index__`; not a `bool`.
pub fn as_int(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(i) => Ok(i.to_big()),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Ok(i.to_big()),
            _ => Err(not_an_integer(ctx, v)),
        },
        Value::Foreign(_) if ctx.host.has_attr(v, "__index__") => Ok(ctx.host.int(v)?.to_big()),
        _ => Err(not_an_integer(ctx, v)),
    }
}
