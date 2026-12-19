//! The pretty printer's symbols, in Unicode and in ASCII (SymPy's
//! `pretty_symbology`).
//!
//! Whether Unicode is used is a process-wide flag ([`use_unicode`],
//! SymPy's `pretty_use_unicode()`), which the stretchable objects, the
//! operator symbols and the symbol names read. `pretty()` sets it for the
//! time it prints, from its `use_unicode` setting.
//!
//! - [`tables`]: the character tables.
//! - [`symbol`]: symbol names (Greek letters, modifiers, sub- and
//!   superscripts).
//! - [`text`]: line widths and centering.

pub mod symbol;
pub mod tables;
pub mod text;

use std::sync::atomic::{AtomicBool, Ordering};

pub use symbol::{is_subscriptable_in_unicode, modify, pretty_symbol};
pub use text::{center, center_accent, center_pad, is_combining, line_width, splitlines};

use tables::{Shape, XOBJ_ASCII, XOBJ_UNICODE, XSYM};

static USE_UNICODE: AtomicBool = AtomicBool::new(false);

/// Whether the pretty printer draws in Unicode.
pub fn use_unicode() -> bool {
    USE_UNICODE.load(Ordering::Relaxed)
}

/// Sets whether the pretty printer draws in Unicode, returning the
/// previous value.
pub fn set_use_unicode(flag: bool) -> bool {
    USE_UNICODE.swap(flag, Ordering::Relaxed)
}

/// The shape of the stretchable object `symb` in the current symbols.
pub fn shape(symb: &str) -> Option<Shape> {
    let table = if use_unicode() {
        XOBJ_UNICODE
    } else {
        XOBJ_ASCII
    };
    table.iter().find(|(k, _)| *k == symb).map(|(_, s)| *s)
}

/// A stretchable object drawn at some length (SymPy's `xobj`): a single
/// character at length one, else its pieces from top to bottom (or left
/// to right).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XObj {
    One(&'static str),
    Pieces(Vec<&'static str>),
}

/// `xobj(symb, length)`: the object `symb` drawn `length` long; an object
/// with a middle piece is drawn an odd length. None for an unknown object
/// or a length that isn't positive.
pub fn xobj(symb: &str, length: i64) -> Option<XObj> {
    if length <= 0 {
        return None;
    }
    let s = shape(symb)?;
    let mut length = length as usize;
    if s.mid.is_some() && length % 2 == 0 {
        length += 1;
    }
    if length == 1 {
        return Some(XObj::One(s.one));
    }
    let mid = s.mid.unwrap_or(s.ext);
    let next = (length - 2) / 2;
    let nmid = (length - 2) - next * 2;
    let mut res = Vec::with_capacity(length);
    res.push(s.top);
    res.extend(std::iter::repeat_n(s.ext, next));
    res.extend(std::iter::repeat_n(mid, nmid));
    res.extend(std::iter::repeat_n(s.ext, next));
    res.push(s.bot);
    Some(XObj::Pieces(res))
}

/// `vobj(symb, height)`: the object as lines of one picture.
pub fn vobj(symb: &str, height: i64) -> Option<String> {
    Some(match xobj(symb, height)? {
        // SymPy joins the characters of a single-character string.
        XObj::One(c) => {
            let chars: Vec<String> = c.chars().map(String::from).collect();
            chars.join("\n")
        }
        XObj::Pieces(p) => p.join("\n"),
    })
}

/// `hobj(symb, width)`: the object as one line; empty for a width that
/// isn't positive.
pub fn hobj(symb: &str, width: i64) -> String {
    match xobj(symb, width) {
        Some(XObj::One(c)) => c.to_string(),
        Some(XObj::Pieces(p)) => p.concat(),
        None => String::new(),
    }
}

/// `xsym(sym)`: the operator symbol `sym` in the current symbols.
pub fn xsym(sym: &str) -> Option<&'static str> {
    let (a, u) = XSYM.iter().find(|(k, _)| *k == sym)?.1;
    Some(if use_unicode() { u } else { a })
}

/// `xsym(sym)` for a symbol known to be in the table.
pub(crate) fn xs(sym: &str) -> &'static str {
    xsym(sym).unwrap_or("")
}

/// `pretty_atom(name, default)`: the Unicode symbol of the atom `name`,
/// or `default` in ASCII. None where SymPy raises `KeyError` (no such
/// atom, or ASCII without a default). `j` asks for the imaginary unit
/// as `j`.
pub fn pretty_atom(name: &str, default: Option<&str>, j: bool) -> Option<String> {
    if use_unicode() {
        if name == "ImaginaryUnit" && j {
            return Some("\u{2149}".into());
        }
        tables::lookup(tables::ATOMS, name).map(String::from)
    } else {
        default.map(String::from)
    }
}

/// `pretty_atom(name)` for an atom known to be in the table, in Unicode.
pub(crate) fn atom(name: &str) -> String {
    tables::lookup(tables::ATOMS, name)
        .unwrap_or_default()
        .to_string()
}

/// `annotated(letter)`: a drawing of the letter `F` or `G` (of the
/// hypergeometric and Meijer G-functions) with where to put annotations:
/// `(size, top, bottom, add, picture)`.
pub fn annotated(letter: char) -> Option<(i64, i64, i64, i64, &'static str)> {
    let u = use_unicode();
    Some(match (letter, u) {
        ('F', true) => (2, 0, 2, 0, "\u{250c}\u{2500}\n\u{251c}\u{2500}\n\u{2575}"),
        ('G', true) => (
            3,
            0,
            3,
            1,
            "\u{256d}\u{2500}\u{256e}\n\u{2502}\u{2576}\u{2510}\n\u{2570}\u{2500}\u{256f}",
        ),
        ('F', false) => (3, 0, 3, 0, " _\n|_\n|\n"),
        ('G', false) => (3, 0, 3, 1, " __\n/__\n\\_|"),
        _ => return None,
    })
}

pub mod slim_pr2;
