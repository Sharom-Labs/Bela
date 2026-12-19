//! Builtin integer numeric inspection, properties and rounding adapters.
use crate::objects::builtin_int::{Value, integer};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};

pub(super) fn method(
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if !matches!(
        name,
        "bit_length"
            | "bit_count"
            | "as_integer_ratio"
            | "is_integer"
            | "conjugate"
            | "__trunc__"
            | "__floor__"
            | "__ceil__"
            | "__getnewargs__"
            | "__round__"
            | "real"
            | "imag"
            | "numerator"
            | "denominator"
    ) {
        return Ok(None);
    }
    let kind = if matches!(receiver, Value::Bool(_)) {
        "bool"
    } else {
        "int"
    };
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "{kind}.{name}() takes no keyword arguments"
        )));
    }
    let n = integer(receiver).expect("integer protocol dispatch");
    if name == "__round__" {
        if args.len() > 1 {
            return Err(Error::Type(format!(
                "__round__ expected at most 1 argument, got {}",
                args.len()
            )));
        }
        let result = match args.first() {
            None | Some(Value::None) => n,
            Some(digits) => {
                crate::number::python_int::round(&n, &crate::objects::indexing::integer(digits)?)
            }
        };
        return Ok(Some(Value::integer(result)));
    }
    if !args.is_empty() {
        return Err(Error::Type(format!(
            "{kind}.{name}() takes no arguments ({} given)",
            args.len()
        )));
    }
    Ok(Some(match name {
        "bit_length" => Value::integer(n.bits().into()),
        "bit_count" => Value::integer(n.magnitude().count_ones().into()),
        "as_integer_ratio" => Value::Tuple(vec![Value::integer(n), Value::Int(1)]),
        "__getnewargs__" => Value::Tuple(vec![Value::integer(n)]),
        "is_integer" => Value::Bool(true),
        "imag" => Value::Int(0),
        "denominator" => Value::Int(1),
        _ => Value::integer(n),
    }))
}
