//! Builtin binary64 formatting, shared with integer float-style presentations.
use super::integer_format_spec::{Spec, code_repr, invalid, parse_with_default};
use super::numeric_format_layout::parts;
use crate::{Error, Result};

fn trim(mut text: String) -> String {
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    text
}
fn dot(mut text: String) -> String {
    if !text.contains('.') {
        text.push('.');
    }
    text
}
fn scientific(n: f64, precision: usize) -> (String, i32) {
    let text = format!("{n:.precision$e}");
    let (mantissa, exponent) = text.split_once('e').expect("scientific float");
    (
        mantissa.to_owned(),
        exponent.parse().expect("bounded float exponent"),
    )
}
fn exponent(mantissa: &str, e: i32, upper: bool) -> String {
    format!("{mantissa}{}{e:+03}", if upper { 'E' } else { 'e' })
}
fn finite(n: f64, s: &Spec, add_dot_zero: bool) -> Result<String> {
    let upper = s.code.is_ascii_uppercase();
    if s.code == '\0' && s.precision.is_none() {
        let body = super::strings::py_float_repr(n);
        let body = if add_dot_zero {
            body
        } else {
            body.strip_suffix(".0").unwrap_or(&body).to_owned()
        };
        return Ok(if s.alternate {
            if let Some((m, e)) = body.split_once('e') {
                format!("{}e{e}", dot(m.into()))
            } else {
                dot(body)
            }
        } else {
            body
        });
    }
    let precision = s.precision.unwrap_or(6);
    if precision > 10000 {
        return Err(Error::Unsupported(
            "float formatting exceeds the native precision budget".into(),
        ));
    }
    match s.code {
        'f' | 'F' | '%' => {
            let text = format!("{n:.precision$}");
            Ok(if s.alternate { dot(text) } else { text })
        }
        'e' | 'E' => {
            let (text, e) = scientific(n, precision);
            Ok(exponent(
                &if s.alternate { dot(text) } else { text },
                e,
                upper,
            ))
        }
        _ => {
            let p = precision.max(1);
            let (mantissa, e) = scientific(n, p - 1);
            let add_zero = s.code == '\0' && add_dot_zero;
            if e >= -4 && (e as i64) < p as i64 - i64::from(add_zero) {
                let fractional = (p as i64 - i64::from(e) - 1).max(0) as usize;
                let text = format!("{n:.fractional$}");
                let text = if s.alternate { dot(text) } else { trim(text) };
                Ok(if add_zero && !text.contains('.') {
                    format!("{text}.0")
                } else {
                    text
                })
            } else {
                let text = if s.alternate {
                    dot(mantissa)
                } else {
                    trim(mantissa)
                };
                Ok(exponent(&text, e, upper))
            }
        }
    }
}
fn fraction_group(text: &str, separator: Option<char>) -> String {
    let Some(sep) = separator else {
        return text.to_owned();
    };
    let mut result = String::new();
    for (i, c) in text.chars().enumerate() {
        if i != 0 && i % 3 == 0 {
            result.push(sep);
        }
        result.push(c);
    }
    result
}
pub(super) fn render(n: f64, s: &Spec) -> Result<String> {
    component(n, s, true)
}

pub(super) fn component(n: f64, s: &Spec, add_dot_zero: bool) -> Result<String> {
    if s.precision.is_some_and(|p| p > i32::MAX as usize) {
        return Err(invalid("precision too big"));
    }
    if s.code == 'n' {
        return Err(Error::Unsupported(
            "locale-aware float formatting needs native locale state".into(),
        ));
    }
    let upper = s.code.is_ascii_uppercase();
    let value = if s.code == '%' {
        n.abs() * 100.0
    } else {
        n.abs()
    };
    let mut body = if value.is_nan() {
        if upper { "NAN" } else { "nan" }.into()
    } else if value.is_infinite() {
        if upper { "INF" } else { "inf" }.into()
    } else {
        finite(value, s, add_dot_zero)?
    };
    if s.code == '%' {
        body.push('%');
    }
    let mantissa = body.split(['e', 'E', '%']).next().expect("mantissa");
    let rounded_zero = mantissa.chars().any(|c| c.is_ascii_digit())
        && mantissa.chars().all(|c| c == '0' || c == '.');
    let negative = n.is_sign_negative() && !n.is_nan() && !(s.negative_zero && rounded_zero);
    let head = if negative {
        "-"
    } else {
        match s.sign {
            Some('+') => "+",
            Some(' ') => " ",
            _ => "",
        }
    };
    let end_int = body
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(body.len());
    let mut end_fraction = end_int;
    let mut tail = String::new();
    if body.as_bytes().get(end_int) == Some(&b'.') {
        end_fraction += 1;
        while body
            .as_bytes()
            .get(end_fraction)
            .is_some_and(u8::is_ascii_digit)
        {
            end_fraction += 1;
        }
        tail.push('.');
        tail.push_str(&fraction_group(
            &body[end_int + 1..end_fraction],
            s.fraction_group,
        ));
    }
    tail.push_str(&body[end_fraction..]);
    parts(
        head,
        body[..end_int].to_owned(),
        &tail,
        s,
        s.group.map(|c| (3, c)),
    )
}
pub fn format(n: f64, text: &str) -> Result<String> {
    if text.is_empty() {
        return Ok(super::strings::py_float_repr(n));
    }
    let s = parse_with_default(text, "float", '\0')?;
    if !matches!(s.code, '\0' | 'e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%' | 'n') {
        return Err(invalid(format!(
            "Unknown format code '{}' for object of type 'float'",
            code_repr(s.code)
        )));
    }
    render(n, &s)
}

#[cfg(test)]
#[path = "float_format/tests.rs"]
mod tests;
