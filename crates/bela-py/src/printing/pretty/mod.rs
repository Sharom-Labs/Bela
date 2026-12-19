//! SymPy's `PrettyPrinter` for Python: the Rust pretty printer
//! (`bela_printing::pretty`) on native expressions, with callbacks
//! into Python subclasses and `_pretty` methods, and its methods for
//! everything else.
//!
//! - [`form`]: the `stringPict` and `prettyForm` classes.
//! - [`bela_printing::pretty::symbology`]: `pretty_symbology`'s functions and tables.
//! - [`objects`]: Python containers, matrices, arrays, permutations,
//!   domains and function classes, and the printer's layout helpers
//!   (`_print_seq`, `join`, ...).
//! - [`names`]: the printer's `_print_<Class>` methods.

pub(crate) mod form;
pub(crate) mod names;
pub(crate) mod objects;

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyNotImplementedError, PyValueError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict};
use bela_core::Expr;
use bela_core::display::PrintOrder;
use bela_printing::pretty::Hooked;
use bela_printing::pretty::Pict;
use bela_printing::pretty::PrettyError;
use bela_printing::pretty::PrettyHook;
use bela_printing::pretty::PrettyPrinter;
use bela_printing::pretty::PrettySettings;
use bela_printing::pretty::Root;

use super::dispatch::{dispatch_classes, print_method, printmethod};
use super::methods::BoundPrintMethod;
use super::native::{self, Raised, parse_order};
use crate::Out;
use form::{from_py, to_py};

/// Whether `e` has a node of a user class the Rust printer doesn't draw by
/// its own name.
pub(crate) fn has_python_classes(e: &Expr) -> bool {
    bela_printing::pretty::slim_pr2::has_foreign_classes(e)
}

/// The Rust printer's settings from a printer's `_settings`.
fn pretty_settings(s: &Bound<'_, PyDict>) -> PyResult<PrettySettings> {
    let mut out = PrettySettings::default();
    let flag = |v: &Bound<'_, PyAny>| v.is_truthy();
    for (k, v) in s.iter() {
        match k.extract::<&str>()? {
            "order" => {
                out.order = if v.is_none() {
                    PrintOrder::Default
                } else {
                    parse_order(&v)?
                }
            }
            "full_prec" => {
                out.full_prec = if v.is_instance_of::<PyBool>() {
                    Some(flag(&v)?)
                } else {
                    None
                }
            }
            "use_unicode" => out.use_unicode = if v.is_none() { None } else { Some(flag(&v)?) },
            "wrap_line" => out.wrap_line = flag(&v)?,
            "num_columns" => {
                out.num_columns = if v.is_none() {
                    None
                } else {
                    Some(v.extract()?)
                }
            }
            "use_unicode_sqrt_char" => out.use_unicode_sqrt_char = flag(&v)?,
            "root_notation" => out.root_notation = flag(&v)?,
            "mat_symbol_style" => {
                out.mat_symbol_bold = v.extract::<String>().is_ok_and(|s| s == "bold")
            }
            "imaginary_unit" => {
                out.imaginary_unit_j = v.extract::<String>().is_ok_and(|s| s == "j")
            }
            "perm_cyclic" => out.perm_cyclic = flag(&v)?,
            _ => {}
        }
    }
    Ok(out)
}

/// The Python drawing of node `e`, or None for Rust's.
fn python_print(printer: &Bound<'_, PyAny>, e: &Expr) -> PyResult<Option<Hooked>> {
    let py = printer.py();
    let obj = Out(e.clone()).into_pyobject(py)?;
    let ty = obj.get_type();
    if let Some(pm) = printmethod(printer)?
        && ty.has_attr(&pm)?
    {
        let r = obj.getattr(&pm)?.call1((printer,))?;
        return from_py(&r).map(|p| Some(Hooked::Form(p)));
    }
    // The quantum classes draw natively (their `_pretty`).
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
            // The engine draws the (immutable) arrays.
            if let Some(f) = objects::method(&name)
                && name != "NDimArray"
            {
                return f(printer, &obj, None).map(|p| Some(Hooked::Form(p)));
            }
            return Ok((name != own).then_some(Hooked::As(name)));
        }
        return from_py(&m.call1((&obj,))?).map(|p| Some(Hooked::Form(p)));
    }
    let r = printer.call_method1(intern!(py, "emptyPrinter"), (&obj,))?;
    from_py(&r).map(|p| Some(Hooked::Form(p)))
}

/// The node hook: [`python_print`] at the node's level, with errors kept
/// in `raised`.
fn node_hook<'a>(printer: Bound<'a, PyAny>, raised: Raised) -> PrettyHook<'a> {
    Box::new(move |e, level| {
        if raised.borrow().is_some() {
            return Some(Hooked::Form(Pict::atom("")));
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
            Some(Hooked::Form(Pict::atom("")))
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
) -> PyResult<Pict> {
    let _digits = super::digits::scope(printer.py())?;
    let prep = native::prepare(printer, e, root.order)?;
    let mut s = pretty_settings(&prep.settings)?;
    s.order = prep.order;
    let mut p = PrettyPrinter::new(s);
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
        Some(PrettyError::NotImplemented(m)) => Err(PyNotImplementedError::new_err(m)),
        Some(PrettyError::Value(m)) => Err(PyValueError::new_err(m)),
        Some(PrettyError::Evaluation(e)) => Err(crate::err(e)),
        None => Ok(out),
    }
}

/// `printer._print_<name>(expr, **kwargs)` for the pretty printer: its
/// method for a Python object, else the Rust printer's for an expression;
/// None for anything else (dispatch goes on).
pub(crate) fn call<'py>(
    name: &str,
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = printer.py();
    if let Some(f) = objects::method(name) {
        return Ok(Some(to_py(py, f(printer, expr, kwargs)?)?));
    }
    let Some(e) = native::native_expr(expr) else {
        return Ok(None);
    };
    let kwarg = |k: &str| -> PyResult<Option<Bound<'py, PyAny>>> {
        match kwargs {
            Some(d) => Ok(d.get_item(k)?.filter(|v| !v.is_none())),
            None => Ok(None),
        }
    };
    let text = |k: &str| -> PyResult<Option<String>> {
        kwarg(k)?.map(|v| native::as_string(&v)).transpose()
    };
    let mut root = Root {
        method: Some(name.to_string()),
        ..Root::default()
    };
    if let Some(o) = kwarg("order")? {
        root.order = Some(parse_order(&o)?);
    }
    if let Some(b) = kwarg("bold_name")? {
        root.bold = b.is_truthy()?;
    }
    if let Some(b) = kwarg("sort")? {
        root.sort = b.is_truthy()?;
    }
    root.func_name = text("func_name")?.filter(|s| !s.is_empty());
    root.left = text("left")?;
    root.right = text("right")?;
    root.altchar = text("altchar")?;
    let level: i64 = printer.getattr(intern!(py, "_print_level"))?.extract()?;
    let p = print_native(printer, &e, level - 1, true, &root)?;
    Ok(Some(to_py(py, p)?))
}

/// `printer._print(e)` of a native expression, as a Python picture.
pub(crate) fn print_py<'py>(
    printer: &Bound<'py, PyAny>,
    e: &Expr,
    level: i64,
) -> PyResult<Bound<'py, PyAny>> {
    let p = print_native(printer, e, level, false, &Root::default())?;
    to_py(printer.py(), p)
}

/// `pretty(expr)` with the printer made from the settings: printed with
/// the global Unicode flag set to the `use_unicode` setting, if any.
pub(crate) fn _pretty_doprint<'py>(
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::printing::slim_pr2::call(
        printer.py(),
        "slim_pr2.settings.doprint",
        vec![printer.clone().unbind(), expr.clone().unbind()],
        None,
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<form::PictBase>()?;
    Ok(())
}
