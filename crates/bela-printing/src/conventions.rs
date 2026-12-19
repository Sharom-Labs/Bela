//! Conventions shared by the printers: how a symbol's name splits into a
//! base name, superscripts and subscripts, and whether a derivative
//! uses the partial-derivative symbol.

use crate::expr::{Compound, Expr, Node};

/// Whether `c` is a decimal digit (Unicode category Nd), as `\d` in a
/// Python regular expression: the digits `0`-`9` of each script, which
/// Unicode lays out as runs of ten from a zero.
pub(crate) fn is_decimal(c: char) -> bool {
    decimal_value(c).is_some()
}

/// Decimal value for Unicode 16 Nd characters (the CPython 3.14 table).
pub(crate) fn decimal_value(c: char) -> Option<u32> {
    const ZEROS: &[u32] = &[
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
        0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
        0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
        0xFF10, 0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450,
        0x114D0, 0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50,
        0x11D50, 0x11DA0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0, 0x1E140,
        0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950, 0x1FBF0,
    ];
    let u = c as u32;
    // The mathematical digits: five runs of ten.
    if (0x1D7CE..=0x1D7FF).contains(&u) {
        return Some((u - 0x1D7CE) % 10);
    }
    ZEROS
        .iter()
        .find(|&&z| (z..z + 10).contains(&u))
        .map(|&z| u - z)
}

/// A letter in a Python regular expression's `[^\W\d_]`: a word
/// character that is neither a digit nor an underscore.
fn is_letter(c: char) -> bool {
    c.is_alphanumeric() && !is_decimal(c)
}

/// The base name and a trailing run of digits, when `name` is letters
/// followed by digits (`x12` is `x` with subscript `12`).
fn split_trailing_digits(name: &str) -> Option<(&str, &str)> {
    let i = name.find(|c: char| !is_letter(c))?;
    let (base, digits) = name.split_at(i);
    (!base.is_empty() && digits.chars().all(is_decimal)).then_some((base, digits))
}

/// SymPy's `split_super_sub(text)`: the name, superscripts and subscripts
/// of a symbol name. A superscript follows `^` or `__`, a subscript `_`,
/// and digits ending a name of letters are a first subscript:
/// `a_x^1` is `("a", ["1"], ["x"])`.
pub fn split_super_sub(text: &str) -> (String, Vec<String>, Vec<String>) {
    if text.is_empty() {
        return (String::new(), Vec::new(), Vec::new());
    }
    let chars: Vec<char> = text.chars().collect();
    let find = |c: char, from: usize| {
        chars
            .iter()
            .skip(from)
            .position(|&x| x == c)
            .map_or(chars.len(), |i| i + from)
    };
    let (mut name, mut supers, mut subs) = (None, Vec::new(), Vec::new());
    let mut pos = 0;
    while pos < chars.len() {
        let double = chars[pos..].starts_with(&['_', '_']);
        let start = pos + if double { 2 } else { 1 };
        let next = find('^', start).min(find('_', start));
        let part: String = chars[pos..next].iter().collect();
        pos = next;
        if name.is_none() {
            name = Some(part);
        } else if let Some(p) = part.strip_prefix('^') {
            supers.push(p.to_string());
        } else if let Some(p) = part.strip_prefix("__") {
            supers.push(p.to_string());
        } else if let Some(p) = part.strip_prefix('_') {
            subs.push(p.to_string());
        }
    }
    let mut name = name.unwrap_or_default();
    if let Some((base, digits)) = split_trailing_digits(&name) {
        subs.insert(0, digits.to_string());
        name = base.to_string();
    }
    (name, supers, subs)
}

/// SymPy's `requires_partial(expr)`: whether a derivative of `expr` uses
/// the partial-derivative symbol, that is whether `expr` has more than one
/// free symbol that isn't an integer.
pub fn requires_partial(e: &Expr) -> bool {
    if let Node::Compound(Compound::Derivative, a) = e.node() {
        return requires_partial(&a[0]);
    }
    let free = e.context().free_symbols(e);
    free.iter()
        .filter(|s| crate::assume::facts(s).integer() != Some(true))
        .count()
        > 1
}
