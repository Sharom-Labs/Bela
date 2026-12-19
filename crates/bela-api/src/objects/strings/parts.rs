//! Non-normalizing string partition and literal affix removal protocols.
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
    if !matches!(
        name,
        "partition" | "rpartition" | "removeprefix" | "removesuffix"
    ) {
        return Ok(None);
    }
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "str.{name}() takes no keyword arguments"
        )));
    }
    if args.len() != 1 {
        return Err(Error::Type(format!(
            "str.{name}() takes exactly one argument ({} given)",
            args.len()
        )));
    }
    let removal = matches!(name, "removeprefix" | "removesuffix");
    let Value::Str(part) = &args[0] else {
        let class = if removal && matches!(args[0], Value::None) {
            "None".into()
        } else {
            args[0].type_name()?
        };
        return Err(Error::Type(if removal {
            format!("{name}() argument must be str, not {class}")
        } else {
            format!("must be str, not {class}")
        }));
    };
    if removal {
        let rest = if name == "removeprefix" {
            text.strip_prefix(part.as_str())
        } else {
            text.strip_suffix(part.as_str())
        };
        return Ok(Some(Value::Str(rest.unwrap_or(text).to_owned())));
    }
    if part.is_empty() {
        return Err(Error::InvalidArgument("empty separator".into()));
    }
    let found = if name == "partition" {
        text.find(part.as_str())
    } else {
        text.rfind(part.as_str())
    };
    let parts = match found {
        Some(i) => [&text[..i], part.as_str(), &text[i + part.len()..]],
        None if name == "partition" => [text, "", ""],
        None => ["", "", text],
    };
    Ok(Some(Value::Tuple(
        parts
            .into_iter()
            .map(|s| Value::Str(s.to_owned()))
            .collect(),
    )))
}
