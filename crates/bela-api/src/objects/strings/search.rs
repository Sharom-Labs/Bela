//! Unicode string search and tuple prefix/suffix protocols in the shared engine.
use crate::objects::{Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};

fn bound(value: Option<&Value>, default: usize, len: usize, start: bool) -> Result<usize> {
    let mut n = match value {
        None | Some(Value::None) => return Ok(default),
        Some(v) => indexing::integer(v).map_err(|_| {
            Error::Type("slice indices must be integers or None or have an __index__ method".into())
        })?,
    };
    if n.is_negative() {
        n += BigInt::from(len);
    }
    if n.is_negative() {
        return Ok(0);
    }
    // Preserve an out-of-range start sentinel: clipping it to len would make
    // an empty needle incorrectly match/count at a start beyond the string.
    let limit = len + usize::from(start);
    Ok(n.to_usize().unwrap_or(limit).min(limit))
}
fn window<'a>(text: &'a str, args: &[Value]) -> Result<(usize, Option<&'a str>)> {
    // Unbounded searches and prefix checks need no scan to count characters.
    if args[1..].iter().all(|v| matches!(v, Value::None)) {
        return Ok((0, Some(text)));
    }
    let len = text.chars().count();
    let start = bound(args.get(1), 0, len, true)?;
    let end = bound(args.get(2), len, len, false)?;
    if start > end {
        return Ok((start, None));
    }
    let byte = |i| text.char_indices().nth(i).map_or(text.len(), |(b, _)| b);
    Ok((start, Some(&text[byte(start)..byte(end)])))
}
fn tail(text: Option<&str>, needle: &str, name: &str) -> bool {
    text.is_some_and(|text| {
        if name == "startswith" {
            text.starts_with(needle)
        } else {
            text.ends_with(needle)
        }
    })
}
fn prefix(text: Option<&str>, value: &Value, name: &str) -> Result<Value> {
    if let Value::Tuple(items) = value {
        for item in items {
            let Value::Str(needle) = item else {
                return Err(Error::Type(format!(
                    "tuple for {name} must only contain str, not {}",
                    item.type_name()?
                )));
            };
            if tail(text, needle, name) {
                return Ok(Value::Bool(true));
            }
        }
        return Ok(Value::Bool(false));
    }
    let Value::Str(needle) = value else {
        return Err(Error::Type(format!(
            "{name} first arg must be str or a tuple of str, not {}",
            value.type_name()?
        )));
    };
    Ok(Value::Bool(tail(text, needle, name)))
}
pub(super) fn method(
    text: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if !matches!(
        name,
        "find" | "rfind" | "index" | "rindex" | "count" | "startswith" | "endswith"
    ) {
        return Ok(None);
    }
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "str.{name}() takes no keyword arguments"
        )));
    }
    if args.is_empty() {
        return Err(Error::Type(format!(
            "{name} expected at least 1 argument, got 0"
        )));
    }
    if args.len() > 3 {
        return Err(Error::Type(format!(
            "{name} expected at most 3 arguments, got {}",
            args.len()
        )));
    }
    if matches!(name, "startswith" | "endswith") {
        let (_, view) = window(text, args)?;
        return prefix(view, &args[0], name).map(Some);
    }
    // Search methods validate the needle before the bounds; startswith/endswith
    // validate bounds first, then short-circuit over tuple entries in order.
    let Value::Str(needle) = &args[0] else {
        return Err(Error::Type(format!(
            "{name}() argument 1 must be str, not {}",
            if matches!(args[0], Value::None) {
                "None".into()
            } else {
                args[0].type_name()?
            }
        )));
    };
    let (start, view) = window(text, args)?;
    if name == "count" {
        let count = view.map_or(0, |s| {
            if needle.is_empty() {
                s.chars().count() + 1
            } else {
                s.matches(needle.as_str()).count()
            }
        });
        return Ok(Some(Value::integer(count.into())));
    }
    let found = view.and_then(|s| {
        let byte = if matches!(name, "rfind" | "rindex") {
            s.rfind(needle.as_str())
        } else {
            s.find(needle.as_str())
        };
        byte.map(|i| start + s[..i].chars().count())
    });
    Ok(Some(match found {
        Some(i) => Value::integer(i.into()),
        None if matches!(name, "index" | "rindex") => {
            return Err(Error::InvalidArgument("substring not found".into()));
        }
        None => Value::Int(-1),
    }))
}
