//! String classification using engine-owned, Python-compatible character data.
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};

pub(super) fn method(
    text: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if !matches!(name, "isascii" | "isspace" | "isprintable") {
        return Ok(None);
    }
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "str.{name}() takes no keyword arguments"
        )));
    }
    if !args.is_empty() {
        return Err(Error::Type(format!(
            "str.{name}() takes no arguments ({} given)",
            args.len()
        )));
    }
    let answer = match name {
        "isascii" => text.is_ascii(),
        "isspace" => {
            !text.is_empty()
                && text
                    .chars()
                    .all(crate::objects::builtin_string::split::space)
        }
        _ => {
            let minor = crate::cpython::minor();
            text.chars()
                .all(|c| crate::display::is_printable_character(c, minor))
        }
    };
    Ok(Some(Value::Bool(answer)))
}
