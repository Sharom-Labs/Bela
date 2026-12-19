//! Printing: the parts of SymPy's printing system that don't depend on
//! Python, shared by every printer.
//!
//! The str and repr printers, precedence, the term orders and the number
//! and string formatting live in the kernel (`crate::display`); they are
//! re-exported here under their old names.
//!
//! - [`conventions`]: `split_super_sub` and `requires_partial`, used by
//!   the LaTeX and pretty printers.
//! - [`latex`], [`pretty`], [`mathml`], [`smtlib`]: the mathematical printers.
//!   Source-code printers live in `bela-code-printing`.
//! - [`mro`]: the shared native node class hierarchy.
//! - [`ext`]: printer rules of classes defined outside the printers.
//!
//! A printer here prints a native expression tree. The Python-facing
//! printer framework (class-MRO dispatch, settings resolution, callbacks
//! into Python subclasses) lives in the bindings and drives these printers
//! through the hooks in [`settings`].

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;

mod class_modules;
pub mod complex_format;
pub mod conventions;
pub mod ext;
pub mod float_format;
pub mod indexed;
pub mod integer_format;
mod integer_format_spec;
pub mod lambdify;
pub mod latex;
pub mod mathml;
pub mod mro;
pub mod names;
pub mod native;
mod native_matrix;
pub use native_matrix::install_native_matrix;
mod numeric_format_layout;
pub mod pretty;
pub mod pyobj;
pub mod smtlib;
pub mod string_format;

#[cfg(test)]
mod tests;

pub use crate::display::{
    PrintOrder, ReprPrinter, StrHook, StrPrinter, StrSettings, TermsHook, digits, float,
    float_repr, float_str, float_str_with, is_printable_character, precedence, py_str_repr, repr,
    settings, srepr, str, strings, sympy_float_str, terms_in_order, to_str, to_str_atom_paren,
    to_str_checked, to_str_with,
};

/// `repr(type(obj))` of the SymPy class `name` as Python shows it:
/// `<class 'sympy.integrals.integrals.Integral'>`; a function class shows
/// its bare name (SymPy's `FunctionClass.__repr__`) when `function`.
pub fn sympy_class_repr(name: &str, function: bool) -> String {
    if function {
        return name.to_string();
    }
    match class_modules::CLASS_MODULES.binary_search_by(|(n, _)| (*n).cmp(name)) {
        Ok(i) => format!("<class '{}.{name}'>", class_modules::CLASS_MODULES[i].1),
        Err(_) => format!("<class '{name}'>"),
    }
}

/// `repr(type(e))` of an expression's class (see [`sympy_class_repr`]).
pub fn sympy_type_repr(e: &crate::Expr) -> String {
    let function = matches!(e.node(), crate::Node::Func(..) | crate::Node::Apply(..));
    sympy_class_repr(crate::order::class_name(e), function)
}

pub mod slim_pr3;

#[cfg(test)]
mod test_support;
