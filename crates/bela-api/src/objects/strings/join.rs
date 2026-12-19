//! Native join consumes iterators fully before inspecting element types.
use crate::objects::{Value, iter_value, next_value};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};

pub(super) fn method(
    c: &Context,
    text: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if name != "join" {
        return Ok(None);
    }
    if !kw.is_empty() {
        return Err(Error::Type("str.join() takes no keyword arguments".into()));
    }
    if args.len() != 1 {
        return Err(Error::Type(format!(
            "str.join() takes exactly one argument ({} given)",
            args.len()
        )));
    }
    if !crate::objects::iteration::supports(&args[0]) {
        return Err(Error::Type("can only join an iterable".into()));
    }
    let iterator = iter_value(c, &args[0])?;
    let mut items = Vec::new();
    while let Some(item) = next_value(c, &iterator)? {
        items.try_reserve(1).map_err(|_| Error::Memory)?;
        items.push(item);
    }
    // Empty/singleton joins do not scan an unused separator.
    if items.is_empty() {
        return Ok(Some(Value::Str(String::new())));
    }
    if let [Value::Str(s)] = items.as_slice() {
        return Ok(Some(Value::Str(s.clone())));
    }
    // An iteration failure must win even if an earlier item was not a string.
    // The input cursor remains exhausted if type validation subsequently fails.
    let mut bytes = 0usize;
    let mut scalars = 0usize;
    for (i, item) in items.iter().enumerate() {
        let Value::Str(s) = item else {
            return Err(Error::Type(format!(
                "sequence item {i}: expected str instance, {} found",
                item.type_name()?
            )));
        };
        bytes = bytes.checked_add(s.len()).ok_or(Error::Memory)?;
        scalars = scalars
            .checked_add(s.chars().count())
            .ok_or_else(overflow)?;
    }
    let separators = items.len().saturating_sub(1);
    scalars = scalars
        .checked_add(
            text.chars()
                .count()
                .checked_mul(separators)
                .ok_or_else(overflow)?,
        )
        .ok_or_else(overflow)?;
    if scalars > isize::MAX as usize {
        return Err(overflow());
    }
    bytes = bytes
        .checked_add(text.len().checked_mul(separators).ok_or(Error::Memory)?)
        .ok_or(Error::Memory)?;
    let mut result = String::new();
    result.try_reserve_exact(bytes).map_err(|_| Error::Memory)?;
    for (i, item) in items.iter().enumerate() {
        if i != 0 {
            result.push_str(text);
        }
        let Value::Str(s) = item else {
            unreachable!("validated string sequence")
        };
        result.push_str(s);
    }
    Ok(Some(Value::Str(result)))
}
fn overflow() -> Error {
    Error::Overflow("join() result is too long for a Python string".into())
}
