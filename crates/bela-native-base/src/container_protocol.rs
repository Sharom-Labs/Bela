//! Live, retained container traversal shared by native kernels and value callers.
//! No mathematical method or runtime callback runs under a container lock.
use crate::{Ctx, Result, Value};
use bela_core::Error;

#[derive(Clone, Copy, Debug)]
pub enum Projection {
    Keys,
    Values,
    Items,
}

/// Promote portable owned nodes without copying shared children. Runtime
/// hosts may retain actual builtin containers instead of reconstructing them.
pub fn own(host: &(impl crate::Host + ?Sized), value: Value) -> Result<Value> {
    Ok(match value {
        Value::Dict(items) => {
            let state = crate::shared_map::new();
            for (key, value) in items {
                crate::shared_map::set(host, &state, key, own(host, value)?)?;
            }
            Value::Shared(state.object())
        }
        Value::List(items) => Value::Shared(
            crate::owned_data::new(Value::List(
                items
                    .into_iter()
                    .map(|value| own(host, value))
                    .collect::<Result<_>>()?,
            ))?
            .object(),
        ),
        Value::Tuple(items) => Value::Shared(
            crate::owned_data::new(Value::Tuple(
                items
                    .into_iter()
                    .map(|value| own(host, value))
                    .collect::<Result<_>>()?,
            ))?
            .object(),
        ),
        value => value,
    })
}

/// Native mapping views are live: value replacement is visible, structural
/// mutations raise, and an exhausted cursor stays exhausted. An engine
/// payload answers through its protocol table (`mapping_iter`).
pub fn mapping_iter(value: &Value, projection: Projection) -> Result<Value> {
    if let Value::Shared(object) = value
        && let Some(view) = object.protocols().and_then(|p| p.mapping_iter)
    {
        return view(object, &crate::protocols::native_ctx(), projection);
    }
    if let Value::Dict(items) = value {
        let mut items = items.clone().into_iter();
        return Ok(Value::iter(move || {
            Ok(items
                .next()
                .map(|(key, value)| project(projection, key, value)))
        }));
    }
    Err(no_mapping())
}

pub fn no_mapping() -> crate::NativeError {
    Error::Type("expected an owned mapping".into()).into()
}

pub fn project(projection: Projection, key: Value, value: Value) -> Value {
    match projection {
        Projection::Keys => key,
        Projection::Values => value,
        Projection::Items => Value::Tuple(vec![key, value]),
    }
}

/// Source zip order, including consuming the left item when the right ends.
/// Addition stays in the kernel-supplied raw arithmetic policy.
pub fn zip_map(
    c: &Ctx<'_>,
    left: &Value,
    right: &Value,
    mut combine: impl FnMut(Value, Value) -> Result<Value>,
) -> Result<Value> {
    // Owned value sequences have intrinsic iteration, unlike Foreign/Shared
    // runtime sequences. Do not round-trip them through runtime boxing.
    if let (Value::List(left) | Value::Tuple(left), Value::List(right) | Value::Tuple(right)) =
        (left, right)
    {
        return left
            .iter()
            .zip(right)
            .map(|(a, b)| combine(a.clone(), b.clone()))
            .collect::<Result<Vec<_>>>()
            .map(Value::List);
    }
    let left = c.host.iterator(left)?;
    let right = c.host.iterator(right)?;
    let mut out = Vec::new();
    while let Some(a) = c.host.next_object(&left)? {
        let Some(b) = c.host.next_object(&right)? else {
            break;
        };
        out.push(combine(a, b)?);
    }
    Ok(Value::List(out))
}

/// Values traversal for a mapping whose default algorithm is native data.
/// Foreign views use their actual values lookup (data, not library math).
pub fn values(c: &Ctx<'_>, mapping: &Value) -> Result<Value> {
    if matches!(mapping, Value::Dict(_)) {
        return mapping_iter(mapping, Projection::Values);
    }
    if let Some(object) = c.host.shared_object(mapping)?
        && object.typed::<crate::shared_map::Mapping>().is_some()
    {
        return mapping_iter(&Value::Shared(object), Projection::Values);
    }
    let function = c.host.borrow_attr(mapping, "values")?;
    let view = c.host.call_object(&function, vec![])?;
    c.host.iterator(&view)
}

#[cfg(test)]
#[path = "container_protocol/tests.rs"]
mod tests;
