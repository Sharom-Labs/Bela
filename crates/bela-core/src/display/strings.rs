//! String formatting shared by the printers.

/// Python's `repr` of the float `v`: the shortest digits that round-trip,
/// in fixed notation for exponents from -4 to 15, else scientific
/// (`1e+16`, `1.5e-05`).
pub fn py_float_repr(v: f64) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf" } else { "-inf" }.into();
    }
    let sci = format!("{v:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let (neg, mantissa) = match mantissa.strip_prefix('-') {
        Some(m) => ("-", m),
        None => ("", mantissa),
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if (-4..16).contains(&exp) {
        let point = exp + 1;
        let s = if point <= 0 {
            format!("0.{}{digits}", "0".repeat((-point) as usize))
        } else if point as usize >= digits.len() {
            format!("{digits}{}.0", "0".repeat(point as usize - digits.len()))
        } else {
            format!(
                "{}.{}",
                &digits[..point as usize],
                &digits[point as usize..]
            )
        };
        return format!("{neg}{s}");
    }
    let m = if digits.len() > 1 {
        format!("{}.{}", &digits[..1], &digits[1..])
    } else {
        digits
    };
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{neg}{m}e{sign}{:02}", exp.abs())
}

/// Python's `repr` of the string `s`: single quotes unless `s` has a
/// single quote and no double quote, with backslashes, the quote and
/// control characters escaped.
pub fn py_str_repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    let minor = crate::cpython::minor();
    out.push(q);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if !super::unicode_repr::is_printable(c, minor) => {
                use std::fmt::Write;
                let code = c as u32;
                if code <= 0xff {
                    write!(&mut out, "\\x{code:02x}").unwrap();
                } else if code <= 0xffff {
                    write!(&mut out, "\\u{code:04x}").unwrap();
                } else {
                    write!(&mut out, "\\U{code:08x}").unwrap();
                }
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

#[cfg(test)]
#[path = "strings/tests.rs"]
mod tests;
