//! Numeric format-spec parsing, with CPython binding/error precedence.
use crate::{Error, Result};

#[derive(Clone)]
pub(super) struct Spec {
    pub fill: char,
    pub align: char,
    pub sign: Option<char>,
    pub alternate: bool,
    pub negative_zero: bool,
    pub width: usize,
    pub group: Option<char>,
    pub precision: Option<usize>,
    pub fraction_group: Option<char>,
    pub code: char,
}
pub(super) fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}
fn align(c: char) -> bool {
    matches!(c, '<' | '>' | '=' | '^')
}
fn number(chars: &[char], pos: &mut usize) -> Result<Option<usize>> {
    let mut result = None;
    while let Some(digit) = chars
        .get(*pos)
        .and_then(|c| super::conventions::decimal_value(*c))
    {
        let value = result
            .unwrap_or(0usize)
            .checked_mul(10)
            .and_then(|n| n.checked_add(digit as usize))
            .filter(|n| *n <= isize::MAX as usize)
            .ok_or_else(|| invalid("Too many decimal digits in format string"))?;
        result = Some(value);
        *pos += 1;
    }
    Ok(result)
}
fn separator(chars: &[char], pos: &mut usize) -> Result<Option<char>> {
    let mut group = None;
    if chars.get(*pos) == Some(&',') {
        group = Some(',');
        *pos += 1;
    }
    if chars.get(*pos) == Some(&'_') {
        if group.is_some() {
            return Err(invalid("Cannot specify both ',' and '_'."));
        }
        group = Some('_');
        *pos += 1;
    }
    if group == Some('_') && chars.get(*pos) == Some(&',') {
        return Err(invalid("Cannot specify both ',' and '_'."));
    }
    Ok(group)
}
pub(super) fn code_repr(code: char) -> String {
    if code > ' ' && code.is_ascii() {
        code.to_string()
    } else {
        format!("\\x{:x}", code as u32)
    }
}
pub(super) fn parse(text: &str, kind: &str) -> Result<Spec> {
    parse_with_default(text, kind, 'd')
}

pub(super) fn parse_with_default(text: &str, kind: &str, default_code: char) -> Result<Spec> {
    parse_with_defaults(text, kind, default_code, '>')
}

pub(super) fn parse_with_defaults(
    text: &str,
    kind: &str,
    default_code: char,
    default_align: char,
) -> Result<Spec> {
    let chars: Vec<_> = text.chars().collect();
    let mut pos = 0;
    let mut s = Spec {
        fill: ' ',
        align: default_align,
        sign: None,
        alternate: false,
        negative_zero: false,
        width: 0,
        group: None,
        precision: None,
        fraction_group: None,
        code: default_code,
    };
    let mut explicit_align = false;
    let mut explicit_fill = false;
    if chars.get(1).is_some_and(|c| align(*c)) {
        s.fill = chars[0];
        s.align = chars[1];
        pos = 2;
        explicit_align = true;
        explicit_fill = true;
    } else if chars.first().is_some_and(|c| align(*c)) {
        s.align = chars[0];
        pos = 1;
        explicit_align = true;
    }
    if chars.get(pos).is_some_and(|c| matches!(c, '+' | '-' | ' ')) {
        s.sign = Some(chars[pos]);
        pos += 1;
    }
    if chars.get(pos) == Some(&'z') {
        s.negative_zero = true;
        pos += 1;
    }
    if chars.get(pos) == Some(&'#') {
        s.alternate = true;
        pos += 1;
    }
    if !explicit_fill && chars.get(pos) == Some(&'0') {
        s.fill = '0';
        if !explicit_align && default_align == '>' {
            s.align = '=';
        }
        pos += 1;
    }
    s.width = number(&chars, &mut pos)?.unwrap_or(0);
    s.group = separator(&chars, &mut pos)?;
    if chars.get(pos) == Some(&'.') {
        pos += 1;
        s.precision = number(&chars, &mut pos)?;
        if crate::cpython::minor() >= 14 {
            s.fraction_group = separator(&chars, &mut pos)?;
        }
        if s.precision.is_none() && s.fraction_group.is_none() {
            return Err(invalid("Format specifier missing precision"));
        }
    }
    if chars.len() - pos > 1 {
        return Err(invalid(format!(
            "Invalid format specifier '{text}' for object of type '{kind}'"
        )));
    }
    if let Some(code) = chars.get(pos) {
        s.code = *code;
    }
    for group in [
        s.group,
        if s.code == 'n' {
            s.fraction_group
        } else {
            None
        },
    ]
    .into_iter()
    .flatten()
    {
        let allowed = matches!(s.code, 'd' | 'e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%' | '\0')
            || (group == '_' && matches!(s.code, 'b' | 'o' | 'x' | 'X'));
        if !allowed {
            return Err(invalid(format!(
                "Cannot specify '{group}' with '{}'.",
                code_repr(s.code)
            )));
        }
    }
    Ok(s)
}
