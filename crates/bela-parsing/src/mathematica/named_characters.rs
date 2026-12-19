//! Named-character preprocessing before string/comment/token parsing, matching
//! Mathematica's textual escape layer. This is independent of identifier rules.
use std::borrow::Cow;

use super::Fail;
use super::named_character_data::NAMED_CHARACTERS;

pub fn named_characters_to_unicode(source: &str) -> Result<Cow<'_, str>, Fail> {
    if !source.contains(r"\[") {
        return Ok(Cow::Borrowed(source));
    }
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find(r"\[") {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let len = tail.bytes().take_while(u8::is_ascii_alphabetic).count();
        if len > 0 && tail.as_bytes().get(len) == Some(&b']') {
            let name = &tail[..len];
            let index = NAMED_CHARACTERS
                .binary_search_by_key(&name, |(k, _)| *k)
                .map_err(|_| Fail::Value(format!("Unknown Mathematica named character: {name}")))?;
            out.push_str(NAMED_CHARACTERS[index].1);
            rest = &tail[len + 1..];
        } else {
            // Keep unmatched markers until every syntactically valid match
            // has been replaced. A later unknown name takes ValueError priority.
            out.push_str(r"\[");
            rest = tail;
        }
    }
    out.push_str(rest);
    if out.contains(r"\[") {
        return Err(Fail::Syntax(format!("Unmatched '\\[' in '{out}'")));
    }
    Ok(Cow::Owned(out))
}

#[cfg(test)]
#[path = "named_characters/tests.rs"]
mod tests;
