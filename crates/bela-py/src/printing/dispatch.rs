//! `Printer._print`: which method prints an object.
//!
//! SymPy's rule, for every printer:
//!
//! 1. the object's own `printmethod` (`_sympystr`, `_latex`, ...), unless
//!    the object is a `Basic` class;
//! 2. else the printer's `_print_<Class>` for the first class in the
//!    object's MRO that has one, where an undefined function's classes
//!    start at `AppliedUndef` (so `Function('gamma')` doesn't print as
//!    `gamma`), and a renamed subclass of a known function skips the
//!    known function's name;
//! 3. else the printer's `emptyPrinter`.
//!
//! The str and repr printers print a native expression in Rust instead,
//! calling back for the nodes a Python method prints (see
//! [`super::native`]).

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple, PyType};

use super::classes;
use super::native;

/// The classes `_print` looks for `_print_<name>` methods under, in order.
pub(crate) fn dispatch_classes<'py>(ty: &Bound<'py, PyType>) -> PyResult<Vec<Bound<'py, PyType>>> {
    let py = ty.py();
    let mro = ty.getattr(intern!(py, "__mro__"))?.cast_into::<PyTuple>()?;
    let mut classes: Vec<Bound<'py, PyType>> = mro
        .iter()
        .map(|c| c.cast_into::<PyType>().map_err(PyErr::from))
        .collect::<PyResult<_>>()?;
    for start in [
        classes::applied_undef(py)?,
        classes::undefined_function(py)?,
    ] {
        if let Some(i) = classes.iter().position(|c| c.is(&start)) {
            classes.drain(..i);
        }
    }
    let function = classes::function(py)?;
    if let Some(i) = classes.iter().position(|c| c.is(&function)) {
        let first = classes[0].name()?.to_string();
        let mut kept = Vec::with_capacity(classes.len());
        for (j, c) in classes.into_iter().enumerate() {
            if j >= i {
                kept.push(c);
                continue;
            }
            let name = c.name()?;
            let name = name.to_str()?;
            if name == first || name.ends_with("Base") {
                kept.push(c);
            }
        }
        classes = kept;
    }
    Ok(classes)
}

/// The printer's `printmethod`, if it has one.
pub(crate) fn printmethod<'py>(
    printer: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyString>>> {
    let pm = printer.getattr(intern!(printer.py(), "printmethod"))?;
    if pm.is_none() || !pm.is_truthy()? {
        return Ok(None);
    }
    Ok(Some(pm.cast_into::<PyString>()?))
}

/// The printer's method `_print_<name>`, if it has one.
pub(crate) fn print_method<'py>(
    printer: &Bound<'py, PyAny>,
    class: &Bound<'py, PyType>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let name = format!("_print_{}", class.name()?);
    crate::attr::getattr_opt(printer, &PyString::new(printer.py(), &name))
}

/// Adds `delta` to the printer's `_print_level`.
fn bump_level(printer: &Bound<'_, PyAny>, delta: i64) -> PyResult<()> {
    let py = printer.py();
    let level: i64 = printer.getattr(intern!(py, "_print_level"))?.extract()?;
    printer.setattr(intern!(py, "_print_level"), level + delta)
}

/// SymPy's rule (see the module docs) at the printer's current level.
fn dispatch<'py>(
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = printer.py();
    if let Some(pm) = printmethod(printer)?
        && crate::attr::hasattr(expr, &pm)?
    {
        let basic_class = expr.is_instance_of::<PyType>()
            && expr.cast::<PyType>()?.is_subclass(&classes::basic(py)?)?;
        if !basic_class {
            return expr.getattr(&pm)?.call((printer,), kwargs);
        }
    }
    for class in dispatch_classes(&expr.get_type())? {
        if let Some(m) = print_method(printer, &class)? {
            return m.call((expr,), kwargs);
        }
    }
    printer.call_method1(intern!(py, "emptyPrinter"), (expr,))
}

/// `Printer._print(expr, **kwargs)`.
#[pyfunction]
#[pyo3(signature = (printer, expr, kwargs=None))]
pub(crate) fn _printer_print<'py>(
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let kwargs = kwargs.filter(|k| !k.is_empty());
    if kwargs.is_none()
        && let Some(native::Kind::Code(class)) = native::kind_of(printer)?
        && let Some(item) = super::code::py_item(expr)
    {
        let level: i64 = printer
            .getattr(intern!(printer.py(), "_print_level"))?
            .extract()?;
        let root = bela_code_printing::code::Root::default();
        let s = super::code::print_item(printer, class, &item, level, false, &root)?;
        return Ok(PyString::new(printer.py(), &s).into_any());
    }
    if kwargs.is_none()
        && let Some(kind) = native::kind_of(printer)?
        && let Some(e) = native::native_expr(expr)
    {
        let level: i64 = printer
            .getattr(intern!(printer.py(), "_print_level"))?
            .extract()?;
        if kind == native::Kind::Pretty {
            return super::pretty::print_py(printer, &e, level);
        }
        if let native::Kind::Mathml(_) = kind {
            return super::mathml::print_py(printer, &e, level);
        }
        if kind == native::Kind::Smtlib {
            return super::smtlib::print_py(printer, &e, level);
        }
        let s = native::print(printer, kind, &e, level, native::Root::default())?;
        return Ok(PyString::new(printer.py(), &s).into_any());
    }
    bump_level(printer, 1)?;
    let r = dispatch(printer, expr, kwargs);
    bump_level(printer, -1)?;
    r
}

/// `Printer.doprint(expr)`: `self._str(self._print(expr))`.
#[pyfunction]
pub(crate) fn _printer_doprint<'py>(
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = printer.py();
    let printed = printer.call_method1(intern!(py, "_print"), (expr,))?;
    printer.getattr(intern!(py, "_str"))?.call1((printed,))
}
