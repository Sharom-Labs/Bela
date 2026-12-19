//! SymPy's `MathMLContentPrinter` and `MathMLPresentationPrinter` for
//! Python: the Rust printers (`bela_printing::mathml`) on native
//! expressions, with callbacks into Python subclasses and objects'
//! `_mathml_content` / `_mathml_presentation`, and their methods for
//! Python objects.
//!
//! `_print` returns `xml.dom.minidom` nodes, as SymPy's does; `doprint`
//! writes the Rust tree out directly.
//!
//! - [`dom`]: the Rust tree as minidom nodes, and back.
//! - [`objects`]: Python containers and numbers, `None`, and matrices
//!   that aren't native.

mod dom;
mod objects;

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};
use bela_core::Expr;
use bela_printing::mathml::Hooked;
use bela_printing::mathml::MathmlError;
use bela_printing::mathml::MathmlHook;
use bela_printing::mathml::MathmlPrinter;
use bela_printing::mathml::MathmlSettings;
use bela_printing::mathml::Root;
use bela_printing::mathml::Xml;
use bela_printing::mathml::ascii_charrefs;

use super::dispatch::{dispatch_classes, print_method, printmethod};
use super::methods::BoundPrintMethod;
use super::native::{self, Kind, Raised, parse_order};
use crate::Out;
pub(crate) use dom::{from_dom, to_dom};

/// Whether `printer` is the presentation printer.
fn is_presentation(printer: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(matches!(
        native::kind_of(printer)?,
        Some(Kind::Mathml(true))
    ))
}

/// The Rust printer's settings from a printer's `_settings`.
fn mathml_settings(s: &Bound<'_, PyDict>) -> PyResult<MathmlSettings> {
    let value = crate::native::retained_value(s.as_any());
    crate::native::with_ctx(s.py(), |c| {
        bela_native::ops::slim_pr2_mathml::resolve_settings(c, &value)
    })
}

/// The names of the classes of `obj`'s MRO.
fn mro_names(obj: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    obj.get_type()
        .getattr(intern!(obj.py(), "__mro__"))?
        .try_iter()?
        .map(|c| Ok(c?.cast_into::<PyType>()?.name()?.to_string()))
        .collect()
}

/// The Python printing of node `e`, or None for Rust's.
fn python_print(printer: &Bound<'_, PyAny>, e: &Expr) -> PyResult<Option<Hooked>> {
    let py = printer.py();
    let obj = Out(e.clone()).into_pyobject(py)?;
    let ty = obj.get_type();
    if let Some(pm) = printmethod(printer)?
        && ty.has_attr(&pm)?
    {
        let r = obj.getattr(&pm)?.call1((printer,))?;
        return from_dom(&r).map(|x| Some(Hooked::Node(x)));
    }
    for class in dispatch_classes(&ty)? {
        let Some(m) = print_method(printer, &class)? else {
            continue;
        };
        if m.cast::<BoundPrintMethod>().is_ok() {
            let method = class.name()?.to_string();
            return Ok(Some(Hooked::As {
                method,
                mro: mro_names(&obj)?,
            }));
        }
        return from_dom(&m.call1((&obj,))?).map(|x| Some(Hooked::Node(x)));
    }
    let r = printer.call_method1(intern!(py, "emptyPrinter"), (&obj,))?;
    from_dom(&r).map(|x| Some(Hooked::Node(x)))
}

/// The node hook: [`python_print`] at the node's level, with errors kept
/// in `raised`.
fn node_hook<'a>(printer: Bound<'a, PyAny>, raised: Raised) -> MathmlHook<'a> {
    Box::new(move |e, level| {
        if raised.borrow().is_some() {
            return Some(Hooked::Node(Xml::el("mrow")));
        }
        let key = intern!(printer.py(), "_print_level");
        let r = printer.getattr(key).and_then(|saved| {
            printer.setattr(key, level)?;
            let r = python_print(&printer, e);
            printer.setattr(key, saved)?;
            r
        });
        r.unwrap_or_else(|err| {
            *raised.borrow_mut() = Some(err);
            Some(Hooked::Node(Xml::el("mrow")))
        })
    })
}

/// `printer._print(e)` (or the root method of `root`) from a method
/// running at `level`, in Rust.
pub(crate) fn print_native(
    printer: &Bound<'_, PyAny>,
    e: &Expr,
    level: i64,
    skip: bool,
    root: &Root,
) -> PyResult<Xml> {
    let presentation = is_presentation(printer)?;
    let prep = native::prepare(printer, e, root.order)?;
    let mut s = mathml_settings(&prep.settings)?;
    s.order = prep.order;
    let mut p = MathmlPrinter::new(presentation, s);
    if prep.hooked {
        p.set_hook(node_hook(printer.clone(), prep.raised.clone()));
    }
    if let Some(t) = prep.terms {
        p.set_terms_hook(t);
    }
    let out = p.print_root(e, level, skip, root);
    if let Some(err) = prep.raised.borrow_mut().take() {
        return Err(err);
    }
    // A RecursionError deferred by the printer.
    crate::take_callback_error()?;
    match p.take_error() {
        Some(MathmlError::Value(m)) => Err(PyValueError::new_err(m)),
        Some(MathmlError::Type(m)) => Err(PyTypeError::new_err(m)),
        None => Ok(out),
    }
}

/// `printer._print(e)` of a native expression, as minidom nodes.
pub(crate) fn print_py<'py>(
    printer: &Bound<'py, PyAny>,
    e: &Expr,
    level: i64,
) -> PyResult<Bound<'py, PyAny>> {
    let x = print_native(printer, e, level, false, &Root::default())?;
    to_dom(printer, &x)
}

/// `printer._print_<name>(expr, **kwargs)`: the Rust printer's method for
/// an expression, else the printer's for a Python object; None for
/// anything else (dispatch goes on).
pub(crate) fn call<'py>(
    name: &str,
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = printer.py();
    let Some(e) = native::native_expr(expr) else {
        return match objects::method(is_presentation(printer)?, name) {
            Some(f) => Ok(Some(to_dom(printer, &f(printer, expr)?)?)),
            None => Ok(None),
        };
    };
    let kwarg = |k: &str| -> PyResult<Option<Bound<'py, PyAny>>> {
        match kwargs {
            Some(d) => Ok(d.get_item(k)?.filter(|v| !v.is_none())),
            None => Ok(None),
        }
    };
    let mut root = Root {
        method: Some(name.to_string()),
        ..Root::default()
    };
    if let Some(o) = kwarg("order")? {
        root.order = Some(parse_order(&o)?);
    }
    if let Some(st) = kwarg("style")? {
        root.bold = st.extract::<&str>().is_ok_and(|s| s == "bold");
    }
    let level: i64 = printer.getattr(intern!(py, "_print_level"))?.extract()?;
    let x = print_native(printer, &e, level - 1, true, &root)?;
    Ok(Some(to_dom(printer, &x)?))
}

/// `MathMLPrinterBase.doprint(expr)`: the XML of `Printer._print(expr)`,
/// its non-ASCII characters as character references.
#[pyfunction]
fn _mathml_doprint(printer: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<String> {
    let Some(e) = native::native_expr(expr) else {
        let printed = super::dispatch::_printer_print(printer, expr, None)?;
        let s: String = printed
            .call_method0(intern!(printer.py(), "toxml"))?
            .extract()?;
        return Ok(ascii_charrefs(&s));
    };
    let level: i64 = printer
        .getattr(intern!(printer.py(), "_print_level"))?
        .extract()?;
    let x = print_native(printer, &e, level, false, &Root::default())?;
    Ok(ascii_charrefs(&x.to_xml()))
}

/// `<mo>text</mo>` (`_l_paren`, `_comma`, ...).
#[pyfunction]
fn _mathml_mo<'py>(printer: &Bound<'py, PyAny>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    to_dom(printer, &Xml::leaf("mo", text))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_mathml_doprint, m)?)?;
    m.add_function(wrap_pyfunction!(_mathml_mo, m)?)?;
    Ok(())
}
