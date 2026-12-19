//! Builtin-float protocols, kept distinct from symbolic Float methods.
use crate::number::python_float::{self as kernel, Operation, Output};
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use num_integer::Integer as _;
use std::cmp::Ordering;

fn fromhex(args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    if !kw.is_empty() {
        return Err(Error::Type(
            "float.fromhex() takes no keyword arguments".into(),
        ));
    }
    if args.len() != 1 {
        return Err(Error::Type(format!(
            "float.fromhex() takes exactly one argument ({} given)",
            args.len()
        )));
    }
    let Value::Str(text) = &args[0] else {
        return Err(Error::Type(
            "bad argument type for built-in operation".into(),
        ));
    };
    crate::number::python_float_hex::fromhex(text).map(Value::Float)
}
pub(in crate::objects) fn call(
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if name == "float.fromhex" {
        fromhex(args, kw).map(Some)
    } else {
        Ok(None)
    }
}

fn wrapper_arguments(
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
    count: usize,
) -> Result<()> {
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "wrapper {name}() takes no keyword arguments"
        )));
    }
    if args.len() != count {
        return Err(Error::Type(format!(
            "expected {count} {}, got {}",
            if count == 1 { "argument" } else { "arguments" },
            args.len()
        )));
    }
    Ok(())
}
fn operation(name: &str) -> Option<(Operation, bool)> {
    use Operation::*;
    Some(match name {
        "__add__" => (Add, false),
        "__radd__" => (Add, true),
        "__sub__" => (Sub, false),
        "__rsub__" => (Sub, true),
        "__mul__" => (Mul, false),
        "__rmul__" => (Mul, true),
        "__truediv__" => (TrueDiv, false),
        "__rtruediv__" => (TrueDiv, true),
        "__floordiv__" => (FloorDiv, false),
        "__rfloordiv__" => (FloorDiv, true),
        "__mod__" => (Mod, false),
        "__rmod__" => (Mod, true),
        "__divmod__" => (Divmod, false),
        "__rdivmod__" => (Divmod, true),
        _ => return None,
    })
}
/// Direct float slots return NotImplemented for symbolic or nonnumeric operands;
/// Python's later reflected dispatch is not part of a direct slot invocation.
fn binary(n: f64, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Option<Value>> {
    if let Some((op, reverse)) = operation(name) {
        wrapper_arguments(name, args, kw, 1)?;
        let other = match &args[0] {
            Value::Float(n) => *n,
            Value::Bool(n) => f64::from(u8::from(*n)),
            Value::Int(n) => *n as f64,
            Value::BigInt(n) => kernel::from_integer(n)?,
            _ => return Ok(Some(Value::NotImplemented)),
        };
        let (a, b) = if reverse { (other, n) } else { (n, other) };
        return Ok(Some(match kernel::binary(op, a, b)? {
            Output::Scalar(n) => Value::Float(n),
            Output::Pair(q, r) => Value::Tuple(vec![Value::Float(q), Value::Float(r)]),
        }));
    }
    if matches!(
        name,
        "__eq__" | "__ne__" | "__lt__" | "__le__" | "__gt__" | "__ge__"
    ) {
        wrapper_arguments(name, args, kw, 1)?;
        let order = match &args[0] {
            Value::Float(m) => n.partial_cmp(m),
            Value::Bool(m) => n.partial_cmp(&f64::from(u8::from(*m))),
            Value::Int(m) if m.unsigned_abs() <= 1 << 53 => n.partial_cmp(&(*m as f64)),
            Value::Int(m) => kernel::compare_integer(n, &(*m).into()),
            Value::BigInt(m) => kernel::compare_integer(n, m),
            _ => return Ok(Some(Value::NotImplemented)),
        };
        return Ok(Some(Value::Bool(match name {
            "__eq__" => order == Some(Ordering::Equal),
            "__ne__" => order != Some(Ordering::Equal),
            "__lt__" => order == Some(Ordering::Less),
            "__le__" => matches!(order, Some(Ordering::Less | Ordering::Equal)),
            "__gt__" => order == Some(Ordering::Greater),
            _ => matches!(order, Some(Ordering::Greater | Ordering::Equal)),
        })));
    }
    Ok(None)
}

/// Primitive cells use builtin arithmetic only when both inputs are builtin
/// numbers. A symbolic child must retain the array engine's symbolic result.
pub(in crate::objects) fn primitive_arithmetic(
    name: &str,
    a: &Value,
    b: &Value,
) -> Result<Option<Value>> {
    let numeric = |v: &Value| {
        matches!(
            v,
            Value::Bool(_) | Value::Int(_) | Value::BigInt(_) | Value::Float(_) | Value::Complex(_)
        )
    };
    match (a, b) {
        (Value::Complex(n), other) if numeric(other) => {
            crate::objects::builtin_complex::method(*n, name, std::slice::from_ref(other), &[])
                .map(Some)
        }
        (other, Value::Complex(n)) if numeric(other) => {
            let reverse = match name {
                "__add__" => "__radd__",
                "__sub__" => "__rsub__",
                "__mul__" => "__rmul__",
                "__truediv__" => "__rtruediv__",
                _ => return Ok(None),
            };
            crate::objects::builtin_complex::method(*n, reverse, std::slice::from_ref(other), &[])
                .map(Some)
        }
        (Value::Float(n), other) if numeric(other) => {
            binary(*n, name, std::slice::from_ref(other), &[])
        }
        (other, Value::Float(n)) if numeric(other) => {
            let reverse = match name {
                "__add__" => "__radd__",
                "__sub__" => "__rsub__",
                "__mul__" => "__rmul__",
                "__truediv__" => "__rtruediv__",
                _ => return Ok(None),
            };
            binary(*n, reverse, std::slice::from_ref(other), &[])
        }
        _ => Ok(None),
    }
}

fn power(n: f64, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "wrapper {name}() takes no keyword arguments"
        )));
    }
    if !(1..=2).contains(&args.len()) {
        return Err(Error::Type(format!(
            "expected 1 or 2 arguments, got {}",
            args.len()
        )));
    }
    // Unlike complex power, float power validates the modulus before conversion.
    if args
        .get(1)
        .is_some_and(|modulus| !matches!(modulus, Value::None))
    {
        return Err(Error::Type(
            "pow() 3rd argument not allowed unless all arguments are integers".into(),
        ));
    }
    let other = match &args[0] {
        Value::Float(n) => *n,
        Value::Bool(n) => f64::from(u8::from(*n)),
        Value::Int(n) => *n as f64,
        Value::BigInt(n) => kernel::from_integer(n)?,
        _ => return Ok(Value::NotImplemented),
    };
    let (a, b) = if name == "__rpow__" {
        (other, n)
    } else {
        (n, other)
    };
    use crate::number::python_float_power::{Output, power};
    Ok(match power(a, b)? {
        Output::Float(n) => Value::Float(n),
        Output::Complex(n) => Value::Complex(n),
    })
}
pub(in crate::objects) fn method(
    n: f64,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if name == "__format__" {
        return bela_printing::float_format::format(
            n,
            crate::objects::formatting::spec("float", args, kw)?,
        )
        .map(Value::Str);
    }
    if matches!(name, "__pow__" | "__rpow__") {
        return power(n, name, args, kw);
    }
    if name == "fromhex" {
        return fromhex(args, kw);
    }
    if name == "__round__" {
        if !kw.is_empty() {
            return Err(Error::Type(
                "float.__round__() takes no keyword arguments".into(),
            ));
        }
        if args.len() > 1 {
            return Err(Error::Type(format!(
                "__round__ expected at most 1 argument, got {}",
                args.len()
            )));
        }
        let digits = match args.first() {
            None | Some(Value::None) => None,
            Some(value) => Some(crate::objects::indexing::integer(value)?),
        };
        use crate::number::python_float_round::{Rounded, round};
        return Ok(match round(n, digits.as_ref())? {
            Rounded::Integer(n) => Value::integer(n),
            Rounded::Float(n) => Value::Float(n),
        });
    }
    if let Some(value) = binary(n, name, args, kw)? {
        return Ok(value);
    }
    let wrapper = matches!(
        name,
        "__float__"
            | "__bool__"
            | "__repr__"
            | "__str__"
            | "__neg__"
            | "__pos__"
            | "__abs__"
            | "__int__"
    );
    let builtin = matches!(
        name,
        "conjugate"
            | "hex"
            | "is_integer"
            | "__getnewargs__"
            | "as_integer_ratio"
            | "__trunc__"
            | "__ceil__"
            | "__floor__"
    );
    if !wrapper && !builtin && !matches!(name, "real" | "imag") {
        return Err(Error::Unsupported(format!(
            "builtin float protocol '{name}' is not implemented"
        )));
    }
    if !kw.is_empty() {
        return Err(Error::Type(if wrapper {
            format!("wrapper {name}() takes no keyword arguments")
        } else {
            format!("float.{name}() takes no keyword arguments")
        }));
    }
    if !args.is_empty() {
        return Err(Error::Type(if wrapper {
            format!("expected 0 arguments, got {}", args.len())
        } else {
            format!("float.{name}() takes no arguments ({} given)", args.len())
        }));
    }
    Ok(match name {
        "real" | "__float__" | "__pos__" | "conjugate" => Value::Float(n),
        "imag" => Value::Float(0.0),
        "__neg__" => Value::Float(-n),
        "__abs__" => Value::Float(n.abs()),
        "__bool__" => Value::Bool(n != 0.0),
        "is_integer" => Value::Bool(n.is_finite() && n.fract() == 0.0),
        "__repr__" | "__str__" => Value::Str(crate::display::strings::py_float_repr(n)),
        "__getnewargs__" => Value::Tuple(vec![Value::Float(n)]),
        "hex" => Value::Str(crate::number::python_float_round::hex(n)),
        "as_integer_ratio" | "__int__" | "__trunc__" | "__ceil__" | "__floor__" => {
            let ratio = name == "as_integer_ratio";
            let (a, b) = crate::number::decimal::float_fraction(n).ok_or_else(|| {
                if n.is_nan() {
                    Error::InvalidArgument(
                        if ratio {
                            "cannot convert NaN to integer ratio"
                        } else {
                            "cannot convert float NaN to integer"
                        }
                        .into(),
                    )
                } else {
                    Error::Overflow(
                        if ratio {
                            "cannot convert Infinity to integer ratio"
                        } else {
                            "cannot convert float infinity to integer"
                        }
                        .into(),
                    )
                }
            })?;
            if ratio {
                Value::Tuple(vec![Value::integer(a), Value::integer(b)])
            } else {
                Value::integer(match name {
                    "__ceil__" => a.div_ceil(&b),
                    "__floor__" => a.div_floor(&b),
                    _ => a / b,
                })
            }
        }
        _ => unreachable!(),
    })
}
