//! Primitive retained indexing: native sequence data, not domain algorithms.
use crate::{Ctx, Result, Value};
use bela_core::{Compound, Error, Node};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};

/// PRIVATE_FUNCTIONS: normalize one retained storage axis, including negatives.
pub fn axis_index(c: &Ctx<'_>, key: &Value, len: usize, array: bool) -> Result<usize> {
    let original = c.host.index_integer(key)?;
    let mut index = original.clone();
    let length = bela_core::Integer::from(len as i64);
    if index.is_negative() {
        index = index.add(&length);
    }
    if index.is_negative() || index >= length {
        return Err(if array {
            Error::InvalidArgument(format!("Index ({original}) out of border"))
        } else {
            Error::Index("Index out of range".into())
        }
        .into());
    }
    index
        .to_i64()
        .and_then(|i| usize::try_from(i).ok())
        .ok_or_else(|| Error::Index("Index out of range".into()).into())
}

#[derive(Clone, Copy)]
enum Shape {
    List,
    Tuple,
    ExprTuple,
    Str,
    Bytes,
}

/// Snapshot lookup distinguishes an absent key from errors raised by equality.
pub fn dictionary_item(
    c: &Ctx<'_>,
    entries: &[(Value, Value)],
    index: &Value,
) -> Result<Option<Value>> {
    for (key, item) in entries.iter().rev() {
        if c.host.same_object(key, index) || c.host.eq(key, index)? {
            return Ok(Some(item.clone()));
        }
    }
    Ok(None)
}

pub fn item(c: &Ctx<'_>, value: &Value, index: &Value) -> Result<Value> {
    // prep-N4: select owner protocols, never tensor storage, in runtime indexing.
    if let Some(item) = crate::payload::item(c, value, index) {
        return item;
    }
    if let Value::Expr(expression) = value
        && let Some(item) = crate::registry::expression_routes(expression)
            .iter()
            .find_map(|route| route.protocols.item)
    {
        return item(expression, c, index);
    }
    for bundle in crate::registry::extensions() {
        for route in bundle.item_routes {
            if let crate::payload::Attempt::Handled(value) = (route.native)(c, value, index)? {
                return Ok(value);
            }
        }
    }

    if let Value::Shared(object) = value
        && let Some(state) = object.typed::<crate::shared_map::Mapping>()
    {
        if let Some(item) = crate::shared_map::get(c.host, &state, index)? {
            return Ok(item);
        }
        return Err(crate::NativeError::Key {
            key: index.clone(),
            message: c.host.repr(index)?,
        });
    }
    if let Value::Shared(object) = value
        && let Some(state) = object.typed::<crate::owned_data::Container>()
        && let Some(origin) = crate::owned_data::origin(&state)?
        && let Some(item) = origin.item(index)
    {
        return item;
    }
    let value = crate::owned_data::projection(value)?;
    if let Value::Dict(entries) = &value {
        if let Some(value) = dictionary_item(c, entries, index)? {
            return Ok(value);
        }
        return Err(crate::NativeError::Key {
            key: index.clone(),
            message: c.host.repr(index)?,
        });
    }
    let (items, shape): (Vec<Value>, Shape) = match &value {
        Value::List(items) => (items.clone(), Shape::List),
        Value::Tuple(items) => (items.clone(), Shape::Tuple),
        Value::Expr(expr) if matches!(expr.node(), Node::Compound(Compound::Tuple, _)) => (
            expr.args().iter().cloned().map(Value::Expr).collect(),
            Shape::ExprTuple,
        ),
        Value::Str(text) => (
            text.chars().map(|ch| Value::str(&ch.to_string())).collect(),
            Shape::Str,
        ),
        Value::Bytes(bytes) => (
            bytes
                .iter()
                .map(|byte| Value::int(i64::from(*byte)))
                .collect(),
            Shape::Bytes,
        ),
        _ => {
            return Err(Error::Type(format!(
                "'{}' object is not subscriptable",
                c.host.type_name(&value)
            ))
            .into());
        }
    };
    let kind = match shape {
        Shape::List => "list",
        Shape::Tuple | Shape::ExprTuple => "tuple",
        Shape::Str => "string",
        Shape::Bytes => "byte",
    };
    let length = BigInt::from(items.len());
    if let Value::Slice(slice) = index {
        let (mut start, stop, step) = slice.indices(c, &length)?;
        let mut out = Vec::new();
        while if step.is_negative() {
            start > stop
        } else {
            start < stop
        } {
            out.push(items[start.to_usize().expect("normalized slice index")].clone());
            start += &step;
        }
        return match shape {
            Shape::List => Ok(Value::List(out)),
            Shape::Tuple => Ok(Value::Tuple(out)),
            Shape::ExprTuple => {
                let items = out
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?;
                Ok(Value::Expr(c.core.tuple(&items)?))
            }
            Shape::Str => Ok(Value::str(
                &out.iter()
                    .map(|v| match v {
                        Value::Str(s) => s.as_ref(),
                        _ => unreachable!(),
                    })
                    .collect::<String>(),
            )),
            Shape::Bytes => Ok(Value::Bytes(
                out.iter()
                    .map(|v| match v {
                        Value::Int(i) => i.to_i64().expect("byte") as u8,
                        _ => unreachable!(),
                    })
                    .collect::<Vec<_>>()
                    .into(),
            )),
        };
    }
    if !c.host.supports_index(index)? {
        let message = if matches!(shape, Shape::Str) {
            format!(
                "string indices must be integers, not '{}'",
                c.host.type_name(index)
            )
        } else {
            format!(
                "{kind} indices must be integers or slices, not {}",
                c.host.type_name(index)
            )
        };
        return Err(Error::Type(message).into());
    }
    let index_type = c.host.type_name(index);
    let mut index = c.host.index_integer(index)?.to_big();
    if index.to_isize().is_none() {
        return Err(Error::Index(format!(
            "cannot fit '{index_type}' into an index-sized integer"
        ))
        .into());
    }
    if index.is_negative() {
        index += &length;
    }
    let index = index
        .to_usize()
        .filter(|i| *i < items.len())
        .ok_or_else(|| {
            Error::Index(if matches!(shape, Shape::Bytes) {
                "index out of range".into()
            } else {
                format!("{kind} index out of range")
            })
        })?;
    Ok(items[index].clone())
}

/// Scalar assignment on a fresh, unescaped list builder. Retained runtime
/// containers use their own setter rather than a projected copy.
pub fn set_item(c: &Ctx<'_>, value: &mut Value, index: &Value, item: Value) -> Result<()> {
    if let Value::Shared(object) = value {
        if let Some(state) = object.typed::<crate::shared_map::Mapping>() {
            return crate::shared_map::set(c.host, &state, index.clone(), item);
        }
        if let Some(state) = object.typed::<crate::owned_data::Container>() {
            if let Some(origin) = crate::owned_data::origin(&state)?
                && let Some(result) = origin.set_item(index, &item)
            {
                return result;
            }
            // Intrinsic native data has no runtime callbacks during projection.
            let mut data = crate::owned_data::read(&state)?;
            set_item(c, &mut data, index, item)?;
            return crate::owned_data::write(&state, data);
        }
    }
    let Value::List(items) = value else {
        return Err(Error::Type(format!(
            "'{}' object does not support item assignment",
            c.host.type_name(value)
        ))
        .into());
    };
    let small = match index {
        Value::Int(bela_core::Integer::Small(n)) => isize::try_from(*n).ok(),
        Value::Bool(n) => Some(isize::from(*n)),
        _ => None,
    };
    if let Some(n) = small {
        let position = if n < 0 {
            items.len().checked_sub(n.unsigned_abs())
        } else {
            Some(n as usize)
        }
        .filter(|position| *position < items.len())
        .ok_or_else(|| Error::Index("list assignment index out of range".into()))?;
        items[position] = item;
        return Ok(());
    }
    if let Value::Slice(slice) = index {
        // CPython validates slice indices before requesting the RHS iterator.
        let slice = slice.unpack(c)?;
        let single_step =
            slice.step.is_none() || matches!(&slice.step, Value::Int(n) if n.to_i64() == Some(1));
        let message = if single_step && c.host.cpython_minor() < 14 {
            "can only assign an iterable"
        } else {
            "must assign iterable to extended slice"
        };
        return Err(Error::Type(message.into()).into());
    }
    let (kind, mut n) = match index {
        Value::Int(n) => ("int".to_owned(), n.to_big()),
        Value::Bool(n) => ("bool".to_owned(), BigInt::from(u8::from(*n))),
        _ => {
            if !c.host.supports_index(index)? {
                return Err(Error::Type(format!(
                    "list indices must be integers or slices, not {}",
                    c.host.type_name(index)
                ))
                .into());
            }
            (
                c.host.type_name(index),
                c.host.index_integer(index)?.to_big(),
            )
        }
    };
    if n.to_isize().is_none() {
        return Err(
            Error::Index(format!("cannot fit '{kind}' into an index-sized integer")).into(),
        );
    }
    if n.is_negative() {
        n += BigInt::from(items.len());
    }
    let n = n
        .to_usize()
        .filter(|n| *n < items.len())
        .ok_or_else(|| Error::Index("list assignment index out of range".into()))?;
    items[n] = item;
    Ok(())
}

#[cfg(test)]
#[path = "indexed/tests.rs"]
mod tests;

pub fn scalars(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::List(items) | Value::Tuple(items)
            if items.iter().all(|item| {
                matches!(
                    item,
                    Value::None
                        | Value::Bool(_)
                        | Value::Int(_)
                        | Value::Float(_)
                        | Value::Str(_)
                        | Value::Bytes(_)
                )
            }) =>
        {
            Some(items.clone())
        }
        Value::Str(text) => Some(text.chars().map(|ch| Value::str(&ch.to_string())).collect()),
        Value::Bytes(bytes) => Some(bytes.iter().map(|b| Value::int(i64::from(*b))).collect()),
        _ => None,
    }
}

#[cfg(test)]
#[path = "indexed/mapping_identity_tests.rs"]
mod mapping_identity_tests;
