//! Floats as the str and repr printers print them: mpmath's `to_str` at
//! the Float's decimal precision.

use crate::number::Float;
use bela_mp::mpf as mp;

/// `StrPrinter._print_Float`, stripping trailing zeros or not.
pub fn float_str(f: &Float, strip_zeros: bool) -> String {
    float_str_with(f, strip_zeros, None, None, None)
}

/// `StrPrinter._print_Float` with the `dps`, `min` and `max` settings.
pub fn float_str_with(
    f: &Float,
    strip_zeros: bool,
    dps: Option<i64>,
    min_fixed: Option<i64>,
    max_fixed: Option<i64>,
) -> String {
    let prec = f.prec();
    let dps = dps.unwrap_or(if prec < 5 { 0 } else { mp::prec_to_dps(prec) });
    let rv = mp::to_str(f.mpf(), dps, strip_zeros, min_fixed, max_fixed, false);
    if let Some(r) = rv.strip_prefix("-.0") {
        format!("-0.{r}")
    } else if let Some(r) = rv.strip_prefix(".0") {
        format!("0.{r}")
    } else if let Some(r) = rv.strip_prefix('+') {
        r.to_owned()
    } else {
        rv
    }
}

/// `ReprPrinter._print_Float`.
pub fn float_repr(f: &Float) -> String {
    let r = mp::to_str(f.mpf(), mp::repr_dps(f.prec()), true, None, None, false);
    format!("Float('{r}', precision={})", f.prec())
}

/// `str(f)` at the top level.
pub fn sympy_float_str(f: &Float) -> String {
    float_str(f, false)
}

/// `format(f, '')`: SymPy's `Float.__format__`, which is
/// `format(Decimal(str(f)), '')`, the decimal's scientific string (an
/// upper-case `E`, the exponent signed).
pub fn float_format(f: &Float) -> String {
    decimal_str(&sympy_float_str(f))
}

/// `str(Decimal(s))` of a numeric string `s` (Python's to-scientific-string).
fn decimal_str(s: &str) -> String {
    let (sign, body) = match s.strip_prefix('-') {
        Some(b) => ("-", b),
        None => ("", s.strip_prefix('+').unwrap_or(s)),
    };
    match body {
        "inf" => return format!("{sign}Infinity"),
        "nan" => return "NaN".into(),
        _ => {}
    }
    let (mantissa, exp) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], body[i + 1..].parse::<i64>().unwrap_or(0)),
        None => (body, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut exponent = exp - frac.len() as i64;
    let digits = format!("{int}{frac}");
    let mut digits = digits.trim_start_matches('0').to_string();
    if digits.is_empty() {
        digits.push('0');
    }
    let n = digits.len() as i64;
    let adjusted = exponent + n - 1;
    if exponent <= 0 && adjusted >= -6 {
        if exponent == 0 {
            return format!("{sign}{digits}");
        }
        let point = n + exponent;
        return if point > 0 {
            let (a, b) = digits.split_at(point as usize);
            format!("{sign}{a}.{b}")
        } else {
            format!("{sign}0.{}{digits}", "0".repeat((-point) as usize))
        };
    }
    let (first, rest) = digits.split_at(1);
    let dot = if rest.is_empty() {
        String::new()
    } else {
        format!(".{rest}")
    };
    exponent = adjusted;
    let esign = if exponent >= 0 { "+" } else { "-" };
    format!("{sign}{first}{dot}E{esign}{}", exponent.abs())
}

#[cfg(test)]
#[path = "float/tests.rs"]
mod tests;
