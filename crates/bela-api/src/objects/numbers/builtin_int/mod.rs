//! Builtin int/bool slots; never silently substitute symbolic Integer methods.
use crate::number::python_int::{Division, Operation, Shift, binary, divide, shift, true_divide};
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};

mod protocols;

fn integer(value: &Value) -> Option<BigInt> {
    Some(match value {
        Value::Int(n) => (*n).into(),
        Value::BigInt(n) => n.clone(),
        Value::Bool(n) => i32::from(*n).into(),
        _ => return None,
    })
}
fn operation(name: &str) -> Option<(Operation, bool)> {
    use Operation::*;
    Some(match name {
        "__add__" => (Add, false),
        "__radd__" => (Add, true),
        "__sub__" => (Subtract, false),
        "__rsub__" => (Subtract, true),
        "__mul__" => (Multiply, false),
        "__rmul__" => (Multiply, true),
        "__and__" => (And, false),
        "__rand__" => (And, true),
        "__or__" => (Or, false),
        "__ror__" => (Or, true),
        "__xor__" => (Xor, false),
        "__rxor__" => (Xor, true),
        _ => return None,
    })
}
fn power(receiver: &Value, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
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
    let Some(other) = integer(&args[0]) else {
        return Ok(Value::NotImplemented);
    };
    let modulus = match args.get(1) {
        None | Some(Value::None) => None,
        Some(value) => match integer(value) {
            Some(n) => Some(n),
            None => return Ok(Value::NotImplemented),
        },
    };
    let n = integer(receiver).expect("integer power dispatch");
    let (a, b) = if name == "__rpow__" {
        (&other, &n)
    } else {
        (&n, &other)
    };
    use crate::number::python_int_power::{Output, power};
    Ok(match power(a, b, modulus.as_ref())? {
        Output::Integer(n) => Value::integer(n),
        Output::Float(n) => Value::Float(n),
    })
}
pub(in crate::objects) fn method(
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if name == "__format__" {
        let kind = if matches!(receiver, Value::Bool(_)) {
            "bool"
        } else {
            "int"
        };
        let spec = crate::objects::formatting::spec(kind, args, kw)?;
        return bela_printing::integer_format::format(
            &integer(receiver).expect("integer format dispatch"),
            spec,
            kind,
        )
        .map(Value::Str);
    }
    if matches!(name, "__pow__" | "__rpow__") {
        return power(receiver, name, args, kw);
    }
    if let Some(value) = protocols::method(receiver, name, args, kw)? {
        return Ok(value);
    }
    let n = integer(receiver).expect("integer dispatch");
    let op = operation(name);
    let true_division = matches!(name, "__truediv__" | "__rtruediv__");
    let shifting = match name {
        "__lshift__" => Some((Shift::Left, false)),
        "__rlshift__" => Some((Shift::Left, true)),
        "__rshift__" => Some((Shift::Right, false)),
        "__rrshift__" => Some((Shift::Right, true)),
        _ => None,
    };
    let division = match name {
        "__floordiv__" => Some((Division::Floor, false)),
        "__rfloordiv__" => Some((Division::Floor, true)),
        "__mod__" => Some((Division::Remainder, false)),
        "__rmod__" => Some((Division::Remainder, true)),
        "__divmod__" => Some((Division::Both, false)),
        "__rdivmod__" => Some((Division::Both, true)),
        _ => None,
    };
    let comparison = matches!(
        name,
        "__eq__" | "__ne__" | "__lt__" | "__le__" | "__gt__" | "__ge__"
    );
    let unary = matches!(
        name,
        "__neg__"
            | "__pos__"
            | "__abs__"
            | "__int__"
            | "__index__"
            | "__bool__"
            | "__float__"
            | "__hash__"
            | "__repr__"
            | "__str__"
    );
    let invert = name == "__invert__" && !matches!(receiver, Value::Bool(_));
    if op.is_none()
        && division.is_none()
        && shifting.is_none()
        && !true_division
        && !comparison
        && !unary
        && !invert
    {
        return Err(Error::Unsupported(format!(
            "builtin integer protocol '{name}' is not implemented"
        )));
    }
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "wrapper {name}() takes no keyword arguments"
        )));
    }
    let count = usize::from(
        op.is_some() || division.is_some() || shifting.is_some() || true_division || comparison,
    );
    if args.len() != count {
        return Err(Error::Type(format!(
            "expected {count} {}, got {}",
            if count == 1 { "argument" } else { "arguments" },
            args.len()
        )));
    }
    if count == 1 {
        let Some(other) = integer(&args[0]) else {
            return Ok(Value::NotImplemented);
        };
        if let Some((op, reverse)) = shifting {
            return Ok(Value::integer(if reverse {
                shift(op, &other, &n)?
            } else {
                shift(op, &n, &other)?
            }));
        }
        if true_division {
            return Ok(Value::Float(if name == "__rtruediv__" {
                true_divide(&other, &n)?
            } else {
                true_divide(&n, &other)?
            }));
        }
        if let Some((op, reverse)) = division {
            let (q, r) = if reverse {
                divide(op, &other, &n)?
            } else {
                divide(op, &n, &other)?
            };
            return Ok(match op {
                Division::Floor => Value::integer(q),
                Division::Remainder => Value::integer(r),
                Division::Both => Value::Tuple(vec![Value::integer(q), Value::integer(r)]),
            });
        }
        if let Some((op, reverse)) = op {
            let result = if reverse {
                binary(op, &other, &n)
            } else {
                binary(op, &n, &other)
            };
            return Ok(
                if op.bitwise()
                    && matches!(receiver, Value::Bool(_))
                    && matches!(args[0], Value::Bool(_))
                {
                    Value::Bool(!result.is_zero())
                } else {
                    Value::integer(result)
                },
            );
        }
        return Ok(Value::Bool(match name {
            "__eq__" => n == other,
            "__ne__" => n != other,
            "__lt__" => n < other,
            "__le__" => n <= other,
            "__gt__" => n > other,
            "__ge__" => n >= other,
            _ => unreachable!(),
        }));
    }
    Ok(match name {
        "__hash__" => Value::Int(crate::number::python_int::hash(&n)),
        "__repr__" | "__str__" => Value::Str(match receiver {
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            _ => crate::display::digits::checked_integer_string(
                &n,
                crate::display::digits::builtin_limit(),
            )?,
        }),
        "__float__" => Value::Float(crate::number::python_float::from_integer(&n)?),
        "__neg__" => Value::integer(-n),
        "__abs__" => Value::integer(n.abs()),
        "__invert__" => Value::integer(!n),
        "__bool__" => Value::Bool(!n.is_zero()),
        _ => Value::integer(n),
    })
}
