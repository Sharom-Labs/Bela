//! Python whitespace, character-set trimming and bounded directional splitting.
use crate::objects::{Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use num_traits::ToPrimitive;
use std::collections::HashSet;

// CPython's Unicode whitespace set, including the four ASCII information
// separators that Rust's Unicode White_Space classification does not include.
pub(super) fn space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{1c}'..=' ' | '\u{85}' | '\u{a0}' | '\u{1680}' |
        '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}
fn strip(text: &str, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "str.{name}() takes no keyword arguments"
        )));
    }
    if args.len() > 1 {
        return Err(Error::Type(format!(
            "{name} expected at most 1 argument, got {}",
            args.len()
        )));
    }
    let chars = match args.first() {
        None | Some(Value::None) => None,
        Some(Value::Str(chars)) => Some(chars.chars().collect::<HashSet<_>>()),
        _ => return Err(Error::Type(format!("{name} arg must be None or str"))),
    };
    let predicate = |c| {
        chars
            .as_ref()
            .map_or_else(|| space(c), |chars| chars.contains(&c))
    };
    let text = match name {
        "lstrip" => text.trim_start_matches(predicate),
        "rstrip" => text.trim_end_matches(predicate),
        _ => text.trim_matches(predicate),
    };
    Ok(Value::Str(text.to_owned()))
}
fn whitespace_split(mut text: &str, limit: usize, reverse: bool) -> Vec<&str> {
    let mut parts = Vec::new();
    loop {
        text = if reverse {
            text.trim_end_matches(space)
        } else {
            text.trim_start_matches(space)
        };
        if text.is_empty() {
            break;
        }
        if parts.len() == limit {
            parts.push(text);
            break;
        }
        let boundary = if reverse {
            text.rfind(space)
        } else {
            text.find(space)
        };
        let Some(i) = boundary else {
            parts.push(text);
            break;
        };
        if reverse {
            let next = i + text[i..]
                .chars()
                .next()
                .expect("matched whitespace")
                .len_utf8();
            parts.push(&text[next..]);
            text = &text[..i];
        } else {
            parts.push(&text[..i]);
            text = &text[i..];
        }
    }
    if reverse {
        parts.reverse();
    }
    parts
}
fn split(text: &str, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    let count = args.len() + kw.len();
    if count > 2 {
        return Err(Error::Type(format!(
            "{name}() takes at most 2 {}arguments ({count} given)",
            if args.is_empty() { "keyword " } else { "" }
        )));
    }
    let mut bound = [args.first(), args.get(1)];
    for (key, v) in kw {
        let i = match key.as_str() {
            "sep" => 0,
            "maxsplit" => 1,
            _ => {
                return Err(Error::Type(format!(
                    "{name}() got an unexpected keyword argument '{key}'"
                )));
            }
        };
        if i < args.len() {
            return Err(Error::Type(format!(
                "argument for {name}() given by name ('{key}') and position ({})",
                i + 1
            )));
        }
        bound[i] = Some(v);
    }
    // Clinic converts maxsplit before the implementation checks separator type.
    let n = match bound[1] {
        None => -1,
        Some(v) => indexing::integer(v)?.to_isize().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?,
    };
    let limit = if n < 0 { usize::MAX } else { n as usize };
    let reverse = name == "rsplit";
    let parts = match bound[0] {
        None | Some(Value::None) => whitespace_split(text, limit, reverse),
        Some(Value::Str(sep)) => {
            if sep.is_empty() {
                return Err(Error::InvalidArgument("empty separator".into()));
            }
            let count = limit.saturating_add(1);
            if reverse {
                let mut parts = text.rsplitn(count, sep.as_str()).collect::<Vec<_>>();
                parts.reverse();
                parts
            } else {
                text.splitn(count, sep.as_str()).collect()
            }
        }
        Some(v) => {
            return Err(Error::Type(format!(
                "must be str or None, not {}",
                v.type_name()?
            )));
        }
    };
    Ok(Value::List(
        parts
            .into_iter()
            .map(|s| Value::Str(s.to_owned()))
            .collect(),
    ))
}
pub(super) fn method(
    text: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    match name {
        "strip" | "lstrip" | "rstrip" => strip(text, name, args, kw).map(Some),
        "split" | "rsplit" => split(text, name, args, kw).map(Some),
        _ => Ok(None),
    }
}
