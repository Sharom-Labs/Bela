//! SymPy's printing framework for Python, used by `bela/printing`:
//! the `Printer` base class's dispatch and settings, and the str and repr
//! printers.
//!
//! - [`dispatch`]: `Printer._print`, SymPy's rule for which method prints
//!   an object (its `printmethod`, a `_print_<Class>` method along its
//!   MRO, or `emptyPrinter`). Every printer class uses it, including the
//!   LaTeX and pretty printers.
//! - [`printer`]: settings, global settings, term order, `printer_context`,
//!   `print_function`.
//! - [`precedence`], [`conventions`]: SymPy's `precedence` and
//!   `conventions` modules.
//! - [`native`]: the str and repr printers on native expressions, in Rust,
//!   calling back into Python for nodes a user method prints.
//! - [`methods`], [`names`]: the printers' own `_print_<Class>` methods,
//!   installed on the Python classes; [`containers`]: their methods for
//!   Python containers and other non-expressions; [`polys`]: their
//!   methods for the rings, fields and elements of `sympy.polys`.
//! - [`shared`]: the printing functions' default path, through the
//!   shared native printers the C API runs (one implementation).
//! - [`dot`]: `dotprint` and its helpers; [`tree`]: `tree` and
//!   `print_tree`; [`tableform`]: `TableForm`.
//! - [`mathml`]: the MathML printers, whose methods return
//!   `xml.dom.minidom` nodes.
//!
//! A new printer (LaTeX, pretty, ...) plugs in by giving its Python class
//! a `_bela_native` kind, a Rust printer in `bela_printing` that
//! takes a [`bela_core::display::StrHook`]-style node hook, and an entry
//! in [`native`] and [`names`]; dispatch, settings and the callbacks are
//! shared.

mod agca;
mod classes;
pub(crate) mod code;
mod containers;
pub(crate) mod digits;
mod dispatch;
mod lambdify;
mod latex;
mod mathml;
mod methods;
pub(crate) use methods::is_builtin as is_builtin_print_method;
mod names;
mod native;
mod polys;
pub(crate) mod precedence;
pub(crate) mod pretty;
pub(crate) use pretty::form::from_py as pict_from_py;
mod printer;
mod shared;
pub(crate) use shared::default_fraction_printer;
pub(crate) use shared::doprint as shared_doprint;
pub(crate) use shared::stock_str_defaults;
mod smtlib;

use pyo3::prelude::*;

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<methods::PrintMethod>()?;
    m.add_class::<methods::BoundPrintMethod>()?;
    m.add_class::<printer::PrinterContext>()?;
    m.add_function(wrap_pyfunction!(printer::printer_context, m)?)?;
    m.add_class::<printer::PrintFunction>()?;
    m.add_class::<printer::PrintFunctionDecorator>()?;
    m.add_function(wrap_pyfunction!(dispatch::_printer_print, m)?)?;
    m.add_function(wrap_pyfunction!(dispatch::_printer_doprint, m)?)?;
    m.add_function(wrap_pyfunction!(printer::_printer_init, m)?)?;
    m.add_function(wrap_pyfunction!(printer::_printer_initial_settings, m)?)?;
    m.add_function(wrap_pyfunction!(printer::_printer_set_global_settings, m)?)?;
    m.add_function(wrap_pyfunction!(printer::_printer_order, m)?)?;
    m.add_function(wrap_pyfunction!(printer::_printer_ordered_terms, m)?)?;
    m.add_function(wrap_pyfunction!(printer::_printer_compare_pretty, m)?)?;
    m.add_function(wrap_pyfunction!(printer::print_function, m)?)?;
    m.add_function(wrap_pyfunction!(methods::_install_print_methods, m)?)?;
    m.add_function(wrap_pyfunction!(precedence::_precedence_tables, m)?)?;
    latex::register(m)?;
    code::register(m)?;
    lambdify::register(m)?;
    pretty::register(m)?;
    mathml::register(m)?;
    Ok(())
}

pub(crate) mod slim_pr2;
