//! Python line boundaries and shared keepends truth conversion.
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};

fn boundary(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}
pub(super) fn method(
    text: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if name != "splitlines" {
        return Ok(None);
    }
    let count = args.len() + kw.len();
    if count > 1 {
        return Err(Error::Type(format!(
            "splitlines() takes at most 1 {}argument ({count} given)",
            if args.is_empty() { "keyword " } else { "" }
        )));
    }
    let mut keep = args.first();
    for (key, value) in kw {
        if key != "keepends" {
            return Err(Error::Type(format!(
                "splitlines() got an unexpected keyword argument '{key}'"
            )));
        }
        keep = Some(value);
    }
    let keep = keep
        .map(crate::objects::truth::truth)
        .transpose()?
        .unwrap_or(false);
    let mut chars = text.char_indices().peekable();
    let mut start = 0;
    let mut parts = Vec::new();
    while let Some((i, c)) = chars.next() {
        if !boundary(c) {
            continue;
        }
        let mut end = i + c.len_utf8();
        if c == '\r' && chars.peek().is_some_and(|(_, c)| *c == '\n') {
            chars.next();
            end += 1;
        }
        parts.push(Value::Str(
            text[start..if keep { end } else { i }].to_owned(),
        ));
        start = end;
    }
    if start < text.len() {
        parts.push(Value::Str(text[start..].to_owned()));
    }
    Ok(Some(Value::List(parts)))
}
