//! Builtin complex presentation, composing the shared binary64 formatter.
use super::float_format::component;
use super::integer_format_spec::{code_repr, invalid, parse_with_default};
use super::numeric_format_layout::padded;
use crate::{Error, Result};
use num_complex::Complex64;

pub fn format(n: Complex64, text: &str) -> Result<String> {
    let s = parse_with_default(text, "complex", '\0')?;
    if !matches!(s.code, '\0' | 'e' | 'E' | 'f' | 'F' | 'g' | 'G' | 'n') {
        return Err(invalid(format!(
            "Unknown format code '{}' for object of type 'complex'",
            code_repr(s.code)
        )));
    }
    if s.precision.is_some_and(|p| p > i32::MAX as usize) {
        return Err(invalid("precision too big"));
    }
    if s.fill == '0' {
        return Err(invalid(
            "Zero padding is not allowed in complex format specifier",
        ));
    }
    if s.align == '=' {
        return Err(invalid(
            "'=' alignment flag is not allowed in complex format specifier",
        ));
    }
    if s.width > 1_000_000 {
        return Err(Error::Unsupported(
            "complex formatting exceeds the native padding budget".into(),
        ));
    }
    // Omission and parentheses depend on the original real component, before
    // decimal rounding or negative-zero coercion of either component.
    let default_type = s.code == '\0';
    let skip_real = default_type && n.re == 0.0 && !n.re.is_sign_negative();
    let parentheses = default_type && !skip_real;
    let mut part = s.clone();
    part.width = 0;
    part.align = '<';
    part.fill = ' ';
    // Format even an omitted component: its precision/locale errors still
    // precede imaginary-component rendering, as on the source runtime.
    let real = component(n.re, &part, false)?;
    if !skip_real {
        part.sign = Some('+');
    }
    let imaginary = component(n.im, &part, false)?;
    let body = if skip_real {
        format!("{imaginary}j")
    } else if parentheses {
        format!("({real}{imaginary}j)")
    } else {
        format!("{real}{imaginary}j")
    };
    Ok(padded("", &body, &s))
}

#[cfg(test)]
#[path = "complex_format/tests.rs"]
mod tests;
