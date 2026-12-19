//! Readers of Python-shaped argument values shared by the function-heavy
//! small packages (`crypto`, `discrete`, `external`, `utilities`): the
//! text of a `str`, `list(v)` of any iterable, integers by SymPy's
//! `as_int`, and the error constructors of their exceptions.

use num_bigint::BigInt;
use bela_core::{Error, Integer, Number};

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

pub fn value_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

pub fn type_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::Type(m.into()))
}

pub fn index_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::Index(m.into()))
}

pub fn assertion() -> NativeError {
    NativeError::Core(Error::Assertion(String::new()))
}

pub fn zero_division(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::ZeroDivision(m.into()))
}

pub fn int_val(n: BigInt) -> Value {
    Value::Int(Integer::from_big(n))
}

pub fn ints(v: impl IntoIterator<Item = BigInt>) -> Value {
    Value::List(v.into_iter().map(int_val).collect())
}

pub fn text(s: impl AsRef<str>) -> Value {
    Value::str(s.as_ref())
}

/// The text of a `str` argument, or None for any other value.
pub fn str_of(ctx: &Ctx<'_>, v: &Value) -> Option<String> {
    ctx.string_value(v)
}

/// `list(v)`: the items of any iterable, a `str`'s characters included.
pub fn list(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) | Value::FrozenSet(xs) => {
            Ok(xs.clone())
        }
        Value::Dict(kv) => Ok(kv.iter().map(|(k, _)| k.clone()).collect()),
        Value::Str(s) => Ok(s.chars().map(|c| Value::str(&c.to_string())).collect()),
        _ => {
            if let Some(s) = ctx.host.str_arg(v) {
                return Ok(s.chars().map(|c| Value::str(&c.to_string())).collect());
            }
            let it = ctx.host.iterator(v)?;
            let mut out = Vec::new();
            while let Some(x) = ctx.host.next_item(&it)? {
                out.push(x);
            }
            Ok(out)
        }
    }
}

/// `len(v)` of a sized value.
pub fn len(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) | Value::FrozenSet(xs) => Ok(xs.len()),
        Value::Dict(kv) => Ok(kv.len()),
        Value::Str(s) => Ok(s.chars().count()),
        Value::Foreign(_) => {
            if let Some(s) = ctx.host.str_arg(v) {
                return Ok(s.chars().count());
            }
            let n = ctx.host.call_method(v, "__len__", vec![], vec![])?;
            usize_of(ctx, &n)
        }
        _ => Err(type_error(format!(
            "object of type '{}' has no len()",
            ctx.host.type_name(v)
        ))),
    }
}

/// An exact integer value (a Python `int`, `bool` or SymPy `Integer`)
/// without any error: None for anything else.
pub fn exact_int(v: &Value) -> Option<BigInt> {
    match v {
        Value::Int(i) => Some(i.to_big()),
        Value::Bool(b) => Some(BigInt::from(u8::from(*b))),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Some(i.to_big()),
            _ => None,
        },
        _ => None,
    }
}

/// An integer operand of Python arithmetic (`int`, `bool`, SymPy
/// `Integer`, or an object with `__index__`).
pub fn integer(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    if let Some(i) = exact_int(v) {
        return Ok(i);
    }
    match v {
        Value::Foreign(_) if ctx.host.has_attr(v, "__index__") => Ok(ctx.host.int(v)?.to_big()),
        _ => Err(type_error(format!(
            "'{}' object cannot be interpreted as an integer",
            ctx.host.type_name(v)
        ))),
    }
}

/// A non-negative machine-size count.
pub fn usize_of(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    use num_traits::ToPrimitive;
    integer(ctx, v)?
        .to_usize()
        .ok_or_else(|| value_error("expected a non-negative machine-size integer"))
}

/// An integer result with the kind Python arithmetic gives it: a SymPy
/// `Integer` when any operand was one, else an `int`.
pub fn int_like(ctx: &Ctx<'_>, n: BigInt, operands: &[&Value]) -> Value {
    if operands.iter().any(|v| matches!(v, Value::Expr(_))) {
        Value::Expr(ctx.core.integer(Integer::from_big(n)))
    } else {
        int_val(n)
    }
}

/// Exactly `n` items of a sequence being unpacked (`a, b = key`).
pub fn unpack(ctx: &Ctx<'_>, v: &Value, n: usize) -> Result<Vec<Value>> {
    let items = match v {
        Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::None => {
            return Err(type_error(format!(
                "cannot unpack non-iterable {} object",
                ctx.host.type_name(v)
            )));
        }
        _ => list(ctx, v)?,
    };
    if items.len() != n {
        return Err(NativeError::Core(Error::Unpack {
            expected: n,
            got: items.len(),
        }));
    }
    Ok(items)
}
