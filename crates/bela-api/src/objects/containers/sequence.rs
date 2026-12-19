//! Read-only sequence protocols. Transported list/tuple values remain snapshots.
use crate::objects::{Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};

pub(in crate::objects) fn get(items: &[Value], key: &Value, tuple: bool) -> Result<Value> {
    if let Value::Slice(bounds) = key {
        let values = indexing::slice_range(bounds, items.len())?
            .into_iter()
            .map(|i| items[i].clone())
            .collect();
        return Ok(if tuple {
            Value::Tuple(values)
        } else {
            Value::List(values)
        });
    }
    let kind = if tuple { "tuple" } else { "list" };
    let mut index = indexing::integer(key).map_err(|_| {
        Error::Type(format!(
            "{kind} indices must be integers or slices, not {}",
            key.type_name().unwrap_or_default()
        ))
    })?;
    if index.to_isize().is_none() {
        return Err(Error::Index(format!(
            "cannot fit '{}' into an index-sized integer",
            key.type_name()?
        )));
    }
    if index.is_negative() {
        index += BigInt::from(items.len());
    }
    if index.is_negative() || index >= BigInt::from(items.len()) {
        return Err(Error::Index(format!("{kind} index out of range")));
    }
    Ok(items[index.to_usize().expect("bounded by native length")].clone())
}
pub(in crate::objects) fn method(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let (items, tuple) = match receiver {
        Value::Tuple(v) => (v, true),
        Value::List(v) => (v, false),
        _ => return Ok(None),
    };
    let kind = if tuple { "tuple" } else { "list" };
    if matches!(name, "__eq__" | "__ne__") {
        crate::objects::mapping::comparison_args(name, args, kw)?;
        if !matches!(
            (receiver, &args[0]),
            (Value::List(_), Value::List(_)) | (Value::Tuple(_), Value::Tuple(_))
        ) {
            return Ok(Some(Value::NotImplemented));
        }
        let equal = crate::objects::mapping::equal(c, receiver, &args[0])?;
        return Ok(Some(Value::Bool(if name == "__ne__" {
            !equal
        } else {
            equal
        })));
    }
    if matches!(name, "__contains__" | "count" | "index") {
        return search(c, items, kind, name, args, kw).map(Some);
    }
    if !matches!(name, "__getitem__" | "__len__") {
        return Ok(None);
    }
    if !kw.is_empty() {
        return Err(Error::Type(if name == "__len__" {
            "wrapper __len__() takes no keyword arguments".into()
        } else {
            format!("{kind}.{name}() takes no keyword arguments")
        }));
    }
    if name == "__len__" {
        if !args.is_empty() {
            return Err(Error::Type(format!(
                "expected 0 arguments, got {}",
                args.len()
            )));
        }
        return Ok(Some(Value::integer(items.len().into())));
    }
    if args.len() != 1 {
        return Err(Error::Type(format!(
            "{kind}.__getitem__() takes exactly one argument ({} given)",
            args.len()
        )));
    }
    Ok(Some(get(items, &args[0], tuple)?))
}

/// Normalize the positional bounds of builtin list/tuple.index. Unlike slices,
/// explicit None is invalid. Huge integer bounds clip rather than overflow.
pub(in crate::objects) fn index_bound(value: &Value, length: usize) -> Result<usize> {
    let mut index = indexing::integer(value).map_err(|_| {
        Error::Type("slice indices must be integers or have an __index__ method".into())
    })?;
    let size: BigInt = length.into();
    if index.is_negative() {
        index += &size;
    }
    Ok(if index.is_negative() {
        0
    } else if index >= size {
        length
    } else {
        index.to_usize().expect("bounded by sequence length")
    })
}

fn search(
    c: &Context,
    items: &[Value],
    kind: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if !kw.is_empty() {
        return Err(Error::Type(if name == "__contains__" {
            "wrapper __contains__() takes no keyword arguments".into()
        } else {
            format!("{kind}.{name}() takes no keyword arguments")
        }));
    }
    if name == "index" {
        if args.is_empty() {
            return Err(Error::Type(
                "index expected at least 1 argument, got 0".into(),
            ));
        }
        if args.len() > 3 {
            return Err(Error::Type(format!(
                "index expected at most 3 arguments, got {}",
                args.len()
            )));
        }
    } else if args.len() != 1 {
        return Err(Error::Type(if name == "__contains__" {
            format!("expected 1 argument, got {}", args.len())
        } else {
            format!(
                "{kind}.count() takes exactly one argument ({} given)",
                args.len()
            )
        }));
    }
    let start = if name == "index" && args.len() >= 2 {
        index_bound(&args[1], items.len())?
    } else {
        0
    };
    let stop = if name == "index" && args.len() >= 3 {
        index_bound(&args[2], items.len())?
    } else {
        items.len()
    };
    let mut count = 0usize;
    for (index, value) in items.iter().enumerate().take(stop).skip(start) {
        if crate::objects::mapping::equal(c, value, &args[0])? {
            match name {
                "__contains__" => return Ok(Value::Bool(true)),
                "index" => return Ok(Value::integer(index.into())),
                _ => count += 1,
            }
        }
    }
    match name {
        "__contains__" => Ok(Value::Bool(false)),
        "index" => Err(Error::InvalidArgument(
            if kind == "tuple" || crate::cpython::minor() >= 14 {
                format!("{kind}.index(x): x not in {kind}")
            } else {
                format!("{} is not in list", indexing::repr(&args[0])?)
            },
        )),
        _ => Ok(Value::integer(count.into())),
    }
}
