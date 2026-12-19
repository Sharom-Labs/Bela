//! Unicode-safe nonoverlapping string replacement in the shared engine.
use crate::objects::{Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use num_traits::ToPrimitive;

fn string(value: &Value, position: usize) -> Result<&str> {
    let Value::Str(s) = value else {
        return Err(Error::Type(format!(
            "replace() argument {position} must be str, not {}",
            if matches!(value, Value::None) {
                "None".into()
            } else {
                value.type_name()?
            }
        )));
    };
    Ok(s)
}
fn overflow() -> Error {
    Error::Overflow("replace string is too long".into())
}
pub(super) fn method(
    text: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if name != "replace" {
        return Ok(None);
    }
    let count = args.len() + kw.len();
    if count > 3 {
        return Err(Error::Type(format!(
            "replace() takes at most 3 {}arguments ({count} given)",
            if args.is_empty() { "keyword " } else { "" }
        )));
    }
    if args.len() < 2 {
        return Err(Error::Type(format!(
            "replace() takes at least 2 positional arguments ({} given)",
            args.len()
        )));
    }
    let mut limit = args.get(2);
    for (key, value) in kw {
        if key != "count" {
            return Err(Error::Type(format!(
                "replace() got an unexpected keyword argument '{key}'"
            )));
        }
        limit = Some(value);
    }
    let old = string(&args[0], 1)?;
    let new = string(&args[1], 2)?;
    let count = match limit {
        None => -1,
        Some(v) => indexing::integer(v)?.to_isize().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?,
    };
    if count == 0 || old == new {
        return Ok(Some(Value::Str(text.to_owned())));
    }
    let limit = if count < 0 {
        usize::MAX
    } else {
        count as usize
    };
    let matches = text.match_indices(old).take(limit).count();
    if matches == 0 {
        return Ok(Some(Value::Str(text.to_owned())));
    }
    // Count scalar growth separately from UTF-8 byte capacity: Python string
    // length overflow is distinct from an allocation failure for valid length.
    let scalars = text.chars().count() - old.chars().count() * matches;
    let scalars = new
        .chars()
        .count()
        .checked_mul(matches)
        .and_then(|n| scalars.checked_add(n))
        .ok_or_else(overflow)?;
    if scalars > isize::MAX as usize {
        return Err(overflow());
    }
    let bytes = text.len() - old.len() * matches;
    let bytes = new
        .len()
        .checked_mul(matches)
        .and_then(|n| bytes.checked_add(n))
        .ok_or(Error::Memory)?;
    let mut result = String::new();
    result.try_reserve_exact(bytes).map_err(|_| Error::Memory)?;
    let mut previous = 0;
    // Empty patterns match at scalar boundaries, not at arbitrary UTF-8 bytes.
    for (i, _) in text.match_indices(old).take(limit) {
        result.push_str(&text[previous..i]);
        result.push_str(new);
        previous = i + old.len();
    }
    result.push_str(&text[previous..]);
    Ok(Some(Value::Str(result)))
}
