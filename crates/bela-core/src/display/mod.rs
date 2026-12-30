//! The kernel's own printing: SymPy's `str` and `srepr` of native trees, and
//! the number and string formatting they share. `Display for Expr` and the
//! kernel's messages and names (`Symbol(str(x))`) use it, so it stays in the
//! kernel; the other printers (LaTeX, pretty, MathML, code) are in
//! `bela-printing`, which re-exports these modules under their old
//! `printing::` names.
//!
//! - [`settings`]: the `order` setting and the str printer's settings, and
//!   the hooks a binding passes in (user `_print_<Class>` methods,
//!   `_sympystr`, ...).
//! - [`precedence`]: SymPy's precedence tables and `precedence(expr)`.
//! - [`order`]: the term orders printers use (`Printer._as_ordered_terms`
//!   and the `'old'` order's `_compare_pretty`).
//! - [`str`]: `StrPrinter` (`str`, `sstr`, `sstrrepr`).
//! - [`repr`]: `ReprPrinter` (`srepr`).
//! - [`float`], [`strings`] and [`digits`]: number and string formatting
//!   (and Python's int-string limit) shared by the printers.
//! - [`text`]: `str(e)` with the long texts of shared parts kept once.
//! - [`rules`]: the str/repr/precedence rules of classes defined outside
//!   the printers (registered through `bela_printing::ext`).

pub mod algebraic;
pub mod digits;
pub mod float;
pub mod order;
pub mod precedence;
pub mod repr;
pub mod rules;
pub mod settings;
pub mod str;
pub mod strings;
pub mod text;
mod unicode_repr;
pub use unicode_repr::is_printable as is_printable_character;

use std::fmt;

use crate::expr::Expr;

pub use float::{float_repr, float_str, float_str_with, sympy_float_str};
pub use order::terms_in_order;
pub use precedence::precedence;
pub use repr::ReprPrinter;
pub use settings::{PrintOrder, StrHook, StrSettings, TermsHook};
pub use str::StrPrinter;
pub use strings::py_str_repr;

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&to_str(self))
    }
}

impl fmt::Debug for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Expr({self})")
    }
}

/// `str(e)`, as SymPy prints it.
pub fn to_str(e: &Expr) -> String {
    StrPrinter::new(StrSettings::default()).print_at(e, 0, false)
}

/// Source-visible StrPrinter, including failures of its arithmetic tests.
pub fn to_str_checked(e: &Expr) -> crate::Result<String> {
    StrPrinter::new(StrSettings::default()).print_checked_at(e, 0, false)
}

/// `sstr(e, full_prec=...)` printed at nesting `level` (0 at the top; the
/// elements of a list are at level 1). `full_prec` is None for SymPy's
/// "auto": floats keep their trailing zeros only at the top level.
pub fn to_str_with(e: &Expr, level: u32, full_prec: Option<bool>) -> String {
    let mut p = StrPrinter::new(StrSettings {
        full_prec,
        ..StrSettings::default()
    });
    p.print_at(e, level.into(), false)
}

/// `StrPrinter.parenthesize(e, PRECEDENCE["Atom"] - 1)` one level down (as
/// `_print_Poly` prints its generators).
pub fn to_str_atom_paren(e: &Expr) -> String {
    StrPrinter::new(StrSettings::default()).parenthesize_at(e, precedence::ATOM - 1, 1)
}

/// `srepr(e)`, as SymPy prints it.
pub fn srepr(e: &Expr) -> String {
    ReprPrinter::new(PrintOrder::Default).print_at(e, false)
}
