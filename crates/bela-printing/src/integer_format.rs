//! Builtin integer presentation; independent of symbolic expression printers.
use super::integer_format_spec::{code_repr, invalid, parse};
use super::numeric_format_layout::{padded, parts};
use crate::{Error, Result};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};

fn character(n: &BigInt) -> Result<String> {
    let ordinal = if cfg!(any(windows, target_pointer_width = "32")) {
        n.to_i32().map(i64::from)
    } else {
        n.to_i64()
    }
    .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()))?;
    let code = u32::try_from(ordinal)
        .ok()
        .filter(|n| *n <= 0x10ffff)
        .ok_or_else(|| Error::Overflow("%c arg not in range(0x110000)".into()))?;
    char::from_u32(code).map(|c| c.to_string()).ok_or_else(|| {
        Error::Unsupported(
            "surrogate character formatting needs non-scalar string transport".into(),
        )
    })
}

pub fn format(n: &BigInt, text: &str, kind: &str) -> Result<String> {
    if text.is_empty() {
        if kind == "bool" {
            return Ok(if n.is_zero() { "False" } else { "True" }.into());
        }
        return super::digits::checked_integer_string(n, super::digits::builtin_limit());
    }
    let s = parse(text, kind)?;
    if matches!(s.code, 'e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%') {
        return super::float_format::render(crate::number::python_float::from_integer(n)?, &s);
    }
    if !matches!(s.code, 'b' | 'c' | 'd' | 'o' | 'x' | 'X' | 'n') {
        return Err(invalid(format!(
            "Unknown format code '{}' for object of type '{kind}'",
            code_repr(s.code)
        )));
    }
    if s.precision.is_some() {
        return Err(invalid("Precision not allowed in integer format specifier"));
    }
    if s.negative_zero {
        return Err(invalid(
            "Negative zero coercion (z) not allowed in integer format specifier",
        ));
    }
    if s.code == 'c' {
        if s.sign.is_some() {
            return Err(invalid(
                "Sign not allowed with integer format specifier 'c'",
            ));
        }
        if s.alternate {
            return Err(invalid(
                "Alternate form (#) not allowed with integer format specifier 'c'",
            ));
        }
        let body = character(n)?;
        if s.width > 1_000_000 {
            return Err(Error::Unsupported(
                "integer formatting exceeds the native padding budget".into(),
            ));
        }
        return Ok(padded("", &body, &s));
    }
    if s.code == 'n' {
        return Err(Error::Unsupported(
            "locale-aware integer formatting needs native locale state".into(),
        ));
    }
    let (radix, prefix) = match s.code {
        'b' => (2, "0b"),
        'o' => (8, "0o"),
        'x' => (16, "0x"),
        'X' => (16, "0X"),
        _ => (10, ""),
    };
    let mut digits = if radix == 10 {
        super::digits::checked_integer_string(n, super::digits::builtin_limit())?
            .trim_start_matches('-')
            .to_owned()
    } else {
        n.magnitude().to_str_radix(radix)
    };
    if s.code == 'X' {
        digits.make_ascii_uppercase();
    }
    let sign = if n.is_negative() {
        "-"
    } else {
        match s.sign {
            Some('+') => "+",
            Some(' ') => " ",
            _ => "",
        }
    };
    let head = format!("{sign}{}", if s.alternate { prefix } else { "" });
    let group = s.group.map(|c| (if radix == 10 { 3 } else { 4 }, c));
    parts(&head, digits, "", &s, group)
}

#[cfg(test)]
#[path = "integer_format/tests.rs"]
mod tests;
