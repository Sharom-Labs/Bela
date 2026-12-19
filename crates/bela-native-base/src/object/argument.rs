//! Mechanical argument codecs when an object-model kernel calls an existing
//! value-oriented operation. Borrowing operations keep their objects; legacy
//! mathematical operations receive the same builtin list/tuple/dict data as
//! their ordinary adapter. Class instances and subclasses are never flattened.
use super::{dict, list};
use crate::{Ctx, Result, Value};

pub fn adapt(c: &Ctx<'_>, value: Value) -> Result<Value> {
    recursive(c, value, 0)
}

fn recursive(c: &Ctx<'_>, value: Value, depth: usize) -> Result<Value> {
    if depth >= 256 {
        return Err(bela_core::Error::Recursion("maximum recursion depth exceeded".into()).into());
    }
    let value = if let Some(list) = list::of(&value) {
        Value::List(match list::host(&list)? {
            Some(host) => host.value_items()?,
            None => list::items(&list)?,
        })
    } else if let Some(dict) = dict::of(&value) {
        Value::Dict(match dict::host(&dict)? {
            Some(host) => host.value_items()?,
            None => dict::items(c, &dict)?,
        })
    } else {
        value
    };
    let next = |v| recursive(c, v, depth + 1);
    match value {
        Value::List(items) => items
            .into_iter()
            .map(next)
            .collect::<Result<Vec<_>>>()
            .map(Value::List),
        Value::Tuple(items) => items
            .into_iter()
            .map(next)
            .collect::<Result<Vec<_>>>()
            .map(Value::Tuple),
        Value::Dict(items) => items
            .into_iter()
            .map(|(k, v)| Ok((next(k)?, next(v)?)))
            .collect::<Result<Vec<_>>>()
            .map(Value::Dict),
        other => Ok(other),
    }
}
