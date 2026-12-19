//! SymPy's `LatexPrinter` for Python: the Rust LaTeX printer
//! (`bela_printing::latex`) on native expressions, with callbacks
//! into Python subclasses and `_latex` methods, and its methods for
//! everything else.
//!
//! - [`settings`]: memoized adaptation of the Rust printer's
//!   settings from `_settings`.
//! - [`objects`]: Python containers and numbers, matrices, arrays, `Poly`
//!   and its domains, function classes and `emptyPrinter`.
//! - `DiagramGrid` is handled by the shared object kernel; `Cycle` and `Permutation` print in
//!   `crate::combinatorics` (the forms in `bela_combinatorics`).
//! - [`helpers`]: the printer's helper methods (`parenthesize`,
//!   `_needs_brackets`, `_deal_with_super_sub`, ...) and module tables.

mod helpers;
pub(crate) mod names;
pub(crate) mod objects;
pub(crate) mod settings;

use crate::attr::AttrExt as _;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_core::Expr;
use bela_core::display::PrintOrder;
use bela_core::display::TermsHook;
use bela_printing::latex::Hooked;
use bela_printing::latex::LatexHook;
use bela_printing::latex::LatexPrinter;
use bela_printing::latex::Root as LatexRoot;

use super::dispatch::{dispatch_classes, print_method, printmethod};
use super::methods::BoundPrintMethod;
use super::native::{Raised, Root, as_string, parse_order};
use crate::Out;

pub(crate) use helpers::register;

/// What the shared printing entry computed for the LaTeX printer.
pub(crate) struct Ctx<'a> {
    /// Whether Python code prints some node.
    pub hooked: bool,
    pub terms: Option<TermsHook<'a>>,
    pub raised: Raised,
}

/// Whether `e` has a node of a user class the Rust printer doesn't print
/// by its own name (it may be a subclass of one it does, or of a class the
/// bindings print).
pub(crate) fn has_python_classes(e: &Expr) -> bool {
    bela_printing::latex::slim_pr2::has_foreign_classes(e)
}

/// The printer's method for the class `name` when it prints the Python
/// object (the classes the Rust printer doesn't know, native or not).
pub(crate) fn python_method(name: &str) -> Option<objects::Method> {
    objects::method(name)
        .or_else(|| crate::combinatorics::latex_method(name))
        .or_else(|| super::polys::latex_method(name))
        .or_else(|| super::agca::latex_method(name))
}

/// `f(arg, exp=exp)`, with `exp` only when given.
fn call_exp<'py>(
    f: &Bound<'py, PyAny>,
    arg: &Bound<'py, PyAny>,
    exp: Option<&str>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = f.py();
    match exp {
        Some(x) => {
            let kw = PyDict::new(py);
            kw.set_item("exp", x)?;
            f.call((arg,), Some(&kw))
        }
        None => f.call1((arg,)),
    }
}

/// The Python printing of node `e` (raised to `exp`), or None for Rust's.
fn python_print(
    printer: &Bound<'_, PyAny>,
    e: &Expr,
    exp: Option<&str>,
) -> PyResult<Option<Hooked>> {
    let py = printer.py();
    let obj = Out(e.clone()).into_pyobject(py)?;
    let ty = obj.get_type();
    if let Some(pm) = printmethod(printer)?
        && ty.has_attr(&pm)?
    {
        let m = obj.getattr(&pm)?;
        return as_string(&call_exp(&m, printer, exp)?).map(|s| Some(Hooked::Text(s)));
    }
    // The quantum classes print natively (their `_latex`).
    if bela_physics::quantum::info(e).is_some() {
        return Ok(None);
    }
    let own = ty.name()?.to_string();
    for class in dispatch_classes(&ty)? {
        let Some(m) = print_method(printer, &class)? else {
            continue;
        };
        let name = class.name()?.to_string();
        if m.cast::<BoundPrintMethod>().is_ok() {
            // The engine prints the (immutable) arrays.
            if let Some(f) = python_method(&name)
                && name != "NDimArray"
            {
                return f(printer, &obj).map(|s| Some(Hooked::Text(s)));
            }
            if name == "Basic" {
                // A native node (`pi`, `I`, ...) the printer has no method
                // for prints by its class's `_latex`, which Rust has; only a
                // Python class falls back to `_print_Basic`.
                if !matches!(e.node(), bela_core::Node::Opaque(..)) {
                    return Ok(None);
                }
                return Ok(Some(Hooked::Basic(own)));
            }
            return Ok((name != own).then_some(Hooked::As(name)));
        }
        return as_string(&call_exp(&m, &obj, exp)?).map(|s| Some(Hooked::Text(s)));
    }
    Ok(None)
}

/// The node hook: [`python_print`] at the node's level, with errors kept
/// in `raised`.
fn node_hook<'a>(printer: Bound<'a, PyAny>, raised: Raised) -> LatexHook<'a> {
    Box::new(move |e, level, exp| {
        if raised.borrow().is_some() {
            return Some(Hooked::Text(String::new()));
        }
        let key = intern!(printer.py(), "_print_level");
        let r = printer.getattr(key).and_then(|saved| {
            printer.setattr(key, level)?;
            let r = python_print(&printer, e, exp);
            printer.setattr(key, saved)?;
            r
        });
        r.unwrap_or_else(|err| {
            *raised.borrow_mut() = Some(err);
            Some(Hooked::Text(String::new()))
        })
    })
}

/// `printer._print(e)` (or the root method of `root`) from a method
/// running at `level`, in Rust.
pub(crate) fn print(
    printer: &Bound<'_, PyAny>,
    settings: &Bound<'_, PyDict>,
    e: &Expr,
    level: i64,
    root: &Root,
    ctx: Ctx<'_>,
) -> PyResult<String> {
    let mut s = settings::latex_settings_memo(settings)?;
    if let Some(v) = settings.get_item("order")? {
        let order = if v.is_none() {
            PrintOrder::Default
        } else {
            parse_order(&v)?
        };
        if order != s.order {
            std::rc::Rc::make_mut(&mut s).order = order;
        }
    }
    let mut p = LatexPrinter::with_settings(&s);
    if ctx.hooked {
        p.set_hook(node_hook(printer.clone(), ctx.raised.clone()));
    }
    if let Some(t) = ctx.terms {
        p.set_terms_hook(t);
    }
    let lroot = LatexRoot {
        method: root.method.clone(),
        exp: root.exp.clone(),
        order: root.order,
        bold: root.bold,
    };
    let out = p.print_root(e, level, root.skip, &lroot);
    if let Some(err) = ctx.raised.borrow_mut().take() {
        return Err(err);
    }
    // A RecursionError deferred by the printer.
    crate::take_callback_error()?;
    if let Some(msg) = p.take_error() {
        return Err(pyo3::exceptions::PyValueError::new_err(msg));
    }
    Ok(out)
}
