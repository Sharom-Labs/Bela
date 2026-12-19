//! Primitive string slots, without symbolic-expression coercion.
use crate::objects::{Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
mod classify;
mod join;
mod lines;
mod parts;
mod replace;
mod search;
mod split;

fn get(text: &str, key: &Value) -> Result<Value> {
    if let Value::Slice(bounds) = key {
        let indices = indexing::slice_range(bounds, text.chars().count())?;
        if indices.is_empty() {
            return Ok(Value::Str(String::new()));
        }
        let chars = text.chars().collect::<Vec<_>>();
        return Ok(Value::Str(indices.into_iter().map(|i| chars[i]).collect()));
    }
    let mut index = match indexing::integer(key) {
        Ok(index) => index,
        Err(_) => {
            return Err(Error::Type(format!(
                "string indices must be integers, not '{}'",
                key.type_name()?
            )));
        }
    };
    if index.to_isize().is_none() {
        return Err(Error::Index(format!(
            "cannot fit '{}' into an index-sized integer",
            key.type_name()?
        )));
    }
    let len = text.chars().count();
    if index.is_negative() {
        index += BigInt::from(len);
    }
    if index.is_negative() || index >= BigInt::from(len) {
        return Err(Error::Index("string index out of range".into()));
    }
    Ok(Value::Str(
        text.chars()
            .nth(index.to_usize().expect("bounded string index"))
            .expect("in-range scalar")
            .to_string(),
    ))
}

pub(in crate::objects) fn method(
    c: &Context,
    text: &str,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if let Some(value) = search::method(text, name, args, kw)? {
        return Ok(Some(value));
    }
    if let Some(value) = parts::method(text, name, args, kw)? {
        return Ok(Some(value));
    }
    if let Some(value) = split::method(text, name, args, kw)? {
        return Ok(Some(value));
    }
    if let Some(value) = join::method(c, text, name, args, kw)? {
        return Ok(Some(value));
    }
    if let Some(value) = replace::method(text, name, args, kw)? {
        return Ok(Some(value));
    }
    if let Some(value) = lines::method(text, name, args, kw)? {
        return Ok(Some(value));
    }
    if let Some(value) = classify::method(text, name, args, kw)? {
        return Ok(Some(value));
    }
    if name == "__format__" {
        return bela_printing::string_format::format(
            text,
            crate::objects::formatting::spec("str", args, kw)?,
        )
        .map(|s| Some(Value::Str(s)));
    }
    if !matches!(
        name,
        "__len__"
            | "__str__"
            | "__repr__"
            | "__getitem__"
            | "__contains__"
            | "__add__"
            | "__eq__"
            | "__ne__"
            | "__lt__"
            | "__le__"
            | "__gt__"
            | "__ge__"
    ) {
        return Ok(None);
    }
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "wrapper {name}() takes no keyword arguments"
        )));
    }
    let count = usize::from(!matches!(name, "__len__" | "__str__" | "__repr__"));
    if args.len() != count {
        return Err(Error::Type(format!(
            "expected {count} argument{}, got {}",
            if count == 1 { "" } else { "s" },
            args.len()
        )));
    }
    if name == "__len__" {
        return Ok(Some(Value::integer(text.chars().count().into())));
    }
    if matches!(name, "__str__" | "__repr__") {
        return Ok(Some(Value::Str(if name == "__str__" {
            text.to_owned()
        } else {
            crate::display::strings::py_str_repr(text)
        })));
    }
    if name == "__getitem__" {
        return get(text, &args[0]).map(Some);
    }
    let Value::Str(other) = &args[0] else {
        return match name {
            "__contains__" => Err(Error::Type(format!(
                "'in <string>' requires string as left operand, not {}",
                args[0].type_name()?
            ))),
            "__add__" => Err(Error::Type(format!(
                "can only concatenate str (not \"{}\") to str",
                args[0].type_name()?
            ))),
            _ => Ok(Some(Value::NotImplemented)),
        };
    };
    Ok(Some(match name {
        "__contains__" => Value::Bool(text.contains(other.as_str())),
        "__add__" => Value::Str(format!("{text}{other}")),
        "__eq__" => Value::Bool(text == other),
        "__ne__" => Value::Bool(text != other),
        "__lt__" => Value::Bool(text < other.as_str()),
        "__le__" => Value::Bool(text <= other.as_str()),
        "__gt__" => Value::Bool(text > other.as_str()),
        "__ge__" => Value::Bool(text >= other.as_str()),
        _ => unreachable!("validated string slot"),
    }))
}
