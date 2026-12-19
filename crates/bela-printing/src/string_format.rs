//! Builtin string presentation; precision counts Unicode scalar characters.
use super::integer_format_spec::{code_repr, invalid, parse_with_defaults};
use super::numeric_format_layout::padded;
use crate::{Error, Result};

pub fn format(value: &str, text: &str) -> Result<String> {
    if text.is_empty() {
        return Ok(value.to_owned());
    }
    let s = parse_with_defaults(text, "str", 's', '<')?;
    if s.code != 's' {
        return Err(invalid(format!(
            "Unknown format code '{}' for object of type 'str'",
            code_repr(s.code)
        )));
    }
    if let Some(sign) = s.sign {
        return Err(invalid(if sign == ' ' {
            "Space not allowed in string format specifier"
        } else {
            "Sign not allowed in string format specifier"
        }));
    }
    if s.negative_zero {
        return Err(invalid(
            "Negative zero coercion (z) not allowed in string format specifier",
        ));
    }
    if s.alternate {
        return Err(invalid(
            "Alternate form (#) not allowed in string format specifier",
        ));
    }
    if s.align == '=' {
        return Err(invalid(
            "'=' alignment not allowed in string format specifier",
        ));
    }
    if s.width > 1_000_000 {
        return Err(Error::Unsupported(
            "string formatting exceeds the native padding budget".into(),
        ));
    }
    let body = match s.precision {
        Some(p) => value.chars().take(p).collect::<String>(),
        None => value.to_owned(),
    };
    Ok(padded("", &body, &s))
}

#[cfg(test)]
#[path = "string_format/tests.rs"]
mod tests;
