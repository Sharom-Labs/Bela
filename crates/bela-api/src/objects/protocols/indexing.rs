//! Python index/slice protocols, shared by native object adapters.
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Number, Result};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};

pub(in crate::objects) fn integer(value: &Value) -> Result<BigInt> {
    match value {
        Value::Int(n) => Ok((*n).into()),
        Value::BigInt(n) => Ok(n.clone()),
        Value::Bool(b) => Ok(i64::from(*b).into()),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(n)) => Ok(n.to_big()),
            _ => Err(Error::Type(format!(
                "'{}' object cannot be interpreted as an integer",
                value.type_name()?
            ))),
        },
        _ => Err(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            value.type_name()?
        ))),
    }
}
fn optional(value: &Value) -> Result<Option<BigInt>> {
    if matches!(value, Value::None) {
        return Ok(None);
    }
    integer(value).map(Some).map_err(|_| {
        Error::Type("slice indices must be integers or None or have an __index__ method".into())
    })
}
pub(in crate::objects) fn slice_parts(
    bounds: &[Value; 3],
    len: &BigInt,
) -> Result<(BigInt, BigInt, BigInt)> {
    // CPython validates the step before the other bounds.
    let step = optional(&bounds[2])?;
    if step.as_ref().is_some_and(Zero::is_zero) {
        return Err(Error::InvalidArgument("slice step cannot be zero".into()));
    }
    let start = optional(&bounds[0])?;
    let stop = optional(&bounds[1])?;
    bela_sets::slice_indices(start, stop, step, len)
}
pub(in crate::objects) fn slice_range(bounds: &[Value; 3], len: usize) -> Result<Vec<usize>> {
    let (mut start, stop, step) = slice_parts(bounds, &len.into())?;
    let mut result = vec![];
    while if step.is_positive() {
        start < stop
    } else {
        start > stop
    } {
        result.push(
            start.to_usize().ok_or_else(|| {
                Error::Overflow("normalized slice index does not fit usize".into())
            })?,
        );
        start += &step;
    }
    Ok(result)
}
pub(in crate::objects) fn construct_slice(args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    if !kw.is_empty() {
        return Err(Error::Type("slice() takes no keyword arguments".into()));
    }
    let bounds = match args {
        [stop] => [Value::None, stop.clone(), Value::None],
        [start, stop] => [start.clone(), stop.clone(), Value::None],
        [start, stop, step] => [start.clone(), stop.clone(), step.clone()],
        [] => {
            return Err(Error::Type(
                "slice expected at least 1 argument, got 0".into(),
            ));
        }
        _ => {
            return Err(Error::Type(format!(
                "slice expected at most 3 arguments, got {}",
                args.len()
            )));
        }
    };
    Ok(Value::Slice(Box::new(bounds)))
}
pub(in crate::objects) fn slice_method(
    _c: &Context,
    bounds: &[Value; 3],
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if name == "indices" {
        if !kw.is_empty() {
            return Err(Error::Type(
                "slice.indices() takes no keyword arguments".into(),
            ));
        }
        if args.len() != 1 {
            return Err(Error::Type(format!(
                "slice.indices() takes exactly one argument ({} given)",
                args.len()
            )));
        }
        let len = integer(&args[0])?;
        if len.is_negative() {
            return Err(Error::InvalidArgument(
                "length should not be negative".into(),
            ));
        }
        let (a, b, s) = slice_parts(bounds, &len)?;
        return Ok(Value::Tuple(vec![
            Value::integer(a),
            Value::integer(b),
            Value::integer(s),
        ]));
    }
    if !args.is_empty() || !kw.is_empty() {
        return Err(Error::Type("slice attributes take no arguments".into()));
    }
    Ok(match name {
        "start" => bounds[0].clone(),
        "stop" => bounds[1].clone(),
        "step" => bounds[2].clone(),
        _ => {
            return Err(Error::Unsupported(format!(
                "slice descriptor {name} needs a native adapter"
            )));
        }
    })
}
pub(in crate::objects) fn flat_index(value: &Value, len: usize) -> Result<usize> {
    let mut index = integer(value)?;
    if len == 0 {
        return Err(Error::Index("list index out of range".into()));
    }
    if index.is_negative() {
        index += BigInt::from(len);
    }
    if index.is_negative() || index >= BigInt::from(len) {
        return Err(Error::Index("index out of range".into()));
    }
    Ok(index.to_usize().expect("bounded by usize length"))
}
pub(in crate::objects) fn axis_index(value: &Value, len: usize) -> Result<usize> {
    let mut index = integer(value).map_err(|_| {
        Error::Index(format!(
            "Invalid index a[{}]",
            repr(value).unwrap_or_else(|_| "?".into())
        ))
    })?;
    if index.is_negative() {
        index += BigInt::from(len);
    }
    if index.is_negative() || index >= BigInt::from(len) {
        return Err(Error::Index(format!("Index out of range: a[{index}]")));
    }
    Ok(index.to_usize().expect("bounded by usize length"))
}
pub(in crate::objects) fn indices(value: &Value, len: usize) -> Result<Vec<usize>> {
    match value {
        Value::Slice(bounds) => slice_range(bounds, len),
        Value::List(items) | Value::Tuple(items) => {
            if !items.is_empty() && items.iter().all(|v| matches!(v, Value::Bool(_))) {
                items
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| matches!(v, Value::Bool(true)))
                    .map(|(i, _)| axis_index(&Value::integer(i.into()), len))
                    .collect()
            } else {
                items.iter().map(|v| axis_index(v, len)).collect()
            }
        }
        _ => Ok(vec![axis_index(value, len)?]),
    }
}
pub(in crate::objects) fn repr(value: &Value) -> Result<String> {
    Ok(match value {
        Value::None => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Int(n) => n.to_string(),
        Value::Float(n) => crate::display::strings::py_float_repr(*n),
        Value::Complex(n) => crate::number::python_complex_scalar::repr(*n),
        Value::BigInt(n) => n.to_string(),
        Value::Expr(e) => crate::display::to_str_checked(e)?,
        Value::Str(s) => crate::display::strings::py_str_repr(s),
        Value::List(values) | Value::Tuple(values) | Value::SymbolicTuple(values) => {
            let parts = values.iter().map(repr).collect::<Result<Vec<_>>>()?;
            if matches!(value, Value::Tuple(_) | Value::SymbolicTuple(_)) {
                format!(
                    "({}{})",
                    parts.join(", "),
                    if values.len() == 1 { "," } else { "" }
                )
            } else {
                format!("[{}]", parts.join(", "))
            }
        }
        Value::Slice(bounds) => format!(
            "slice({}, {}, {})",
            repr(&bounds[0])?,
            repr(&bounds[1])?,
            repr(&bounds[2])?
        ),
        _ => {
            return Err(Error::Unsupported(
                "index diagnostic repr for this value is not implemented".into(),
            ));
        }
    })
}
