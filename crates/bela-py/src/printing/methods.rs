//! The str and repr printers' own `_print_<Class>` methods, as Rust
//! descriptors installed on the Python printer classes.
//!
//! A method for a Python container (`_print_list`, `_print_dict`, ...)
//! prints it as SymPy does (see [`super::containers`]). A method for an
//! expression class prints a native expression in Rust, at the caller's
//! level and without consulting the hooks for the expression itself (so a
//! subclass's `_print_Pow` can call `super()._print_Pow(expr)`); for any
//! other object it lets dispatch continue down the MRO, as if the method
//! weren't there.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyType};

use super::containers;
use super::dispatch::{dispatch_classes, print_method};
use super::latex;
use super::names;
use super::native::{self, Kind, Root};

/// `Printer._print_<name>`, unbound.
#[pyclass(frozen, module = "sympy_bela.printing", name = "PrintMethod")]
pub(crate) struct PrintMethod {
    name: String,
}

/// `printer._print_<name>`.
#[pyclass(frozen, module = "sympy_bela.printing", name = "BoundPrintMethod")]
pub(crate) struct BoundPrintMethod {
    method: Py<PrintMethod>,
    printer: Py<PyAny>,
}

impl PrintMethod {
    /// `_print_<name>`, unbound.
    pub(crate) fn new(name: &str) -> PrintMethod {
        PrintMethod {
            name: name.to_string(),
        }
    }
}

/// Whether `v` is one of the printers' own methods.
pub(crate) fn is_builtin(v: &Bound<'_, PyAny>) -> bool {
    v.cast::<PrintMethod>().is_ok() || v.cast::<BoundPrintMethod>().is_ok()
}

#[pymethods]
impl PrintMethod {
    fn __get__(
        slf: Bound<'_, Self>,
        obj: Option<&Bound<'_, PyAny>>,
        _owner: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        Ok(match obj {
            None => slf.into_any().unbind(),
            Some(o) => Py::new(
                py,
                BoundPrintMethod {
                    method: slf.unbind(),
                    printer: o.clone().unbind(),
                },
            )?
            .into_any(),
        })
    }

    #[pyo3(signature = (printer, expr, **kwargs))]
    fn __call__<'py>(
        &self,
        printer: &Bound<'py, PyAny>,
        expr: &Bound<'py, PyAny>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        call(&self.name, printer, expr, kwargs)
    }

    #[getter]
    fn __name__(&self) -> String {
        format!("_print_{}", self.name)
    }

    #[getter]
    fn _bela_builtin(&self) -> bool {
        true
    }
}

#[pymethods]
impl BoundPrintMethod {
    #[pyo3(signature = (expr, **kwargs))]
    fn __call__<'py>(
        &self,
        py: Python<'py>,
        expr: &Bound<'py, PyAny>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        call(&self.method.get().name, self.printer.bind(py), expr, kwargs)
    }

    #[getter]
    fn __name__(&self) -> String {
        self.method.get().__name__()
    }

    #[getter]
    fn __self__(&self, py: Python<'_>) -> Py<PyAny> {
        self.printer.clone_ref(py)
    }

    #[getter]
    fn __func__(&self, py: Python<'_>) -> Py<PrintMethod> {
        self.method.clone_ref(py)
    }

    #[getter]
    fn _bela_builtin(&self) -> bool {
        true
    }
}

/// The method after `name` in the MRO of `expr`'s class, or the printer's
/// `emptyPrinter`, for an object the method doesn't print.
fn continue_dispatch<'py>(
    name: &str,
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let classes = dispatch_classes(&expr.get_type())?;
    let mut rest = classes.iter();
    for c in rest.by_ref() {
        if c.name()?.to_str()? == name {
            break;
        }
    }
    for c in rest {
        if let Some(m) = print_method(printer, c)? {
            return m.call((expr,), kwargs);
        }
    }
    printer.call_method1(intern!(printer.py(), "emptyPrinter"), (expr,))
}

/// `printer._print_<name>(expr, **kwargs)`.
fn call<'py>(
    name: &str,
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = printer.py();
    let kind = native::kind_of(printer)?.unwrap_or(Kind::Str);
    if kind == Kind::Latex {
        return call_latex(name, printer, expr, kwargs);
    }
    if kind == Kind::Pretty {
        return match super::pretty::call(name, printer, expr, kwargs)? {
            Some(r) => Ok(r),
            None => continue_dispatch(name, printer, expr, kwargs),
        };
    }
    if let Kind::Mathml(_) = kind {
        return match super::mathml::call(name, printer, expr, kwargs)? {
            Some(r) => Ok(r),
            None => continue_dispatch(name, printer, expr, kwargs),
        };
    }
    if kind == Kind::Smtlib {
        return match super::smtlib::call(name, printer, expr)? {
            Some(r) => Ok(r),
            None => continue_dispatch(name, printer, expr, kwargs),
        };
    }
    if let Kind::Code(class) = kind {
        return match super::code::call(class, name, printer, expr, kwargs)? {
            Some(r) => Ok(r),
            None => continue_dispatch(name, printer, expr, kwargs),
        };
    }
    if let Some(f) = containers::method(kind, name) {
        return f(printer, expr).map(|s| PyString::new(py, &s).into_any());
    }
    let Some(e) = native::native_expr(expr) else {
        return continue_dispatch(name, printer, expr, kwargs);
    };
    let kwarg = |k: &str| -> PyResult<Option<Bound<'py, PyAny>>> {
        match kwargs {
            Some(d) => d.get_item(k),
            None => Ok(None),
        }
    };
    let mut root = Root {
        skip: true,
        ..Root::default()
    };
    if name == "Pow"
        && let Some(r) = kwarg("rational")?
    {
        root.rational = r.is_truthy()?;
    }
    if name == "Add"
        && let Some(o) = kwarg("order")?
        && !o.is_none()
    {
        root.order = Some(native::parse_order(&o)?);
    }
    let level: i64 = printer.getattr(intern!(py, "_print_level"))?.extract()?;
    let s = native::print(printer, kind, &e, level - 1, root)?;
    Ok(PyString::new(py, &s).into_any())
}

/// `printer._print_<name>(expr, **kwargs)` for the LaTeX printer.
fn call_latex<'py>(
    name: &str,
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = printer.py();
    let done = |s: String| Ok(PyString::new(py, &s).into_any());
    if let Some(f) = latex::python_method(name) {
        return done(f(printer, expr)?);
    }
    let Some(e) = native::native_expr(expr) else {
        return continue_dispatch(name, printer, expr, kwargs);
    };
    let kwarg = |k: &str| -> PyResult<Option<Bound<'py, PyAny>>> {
        match kwargs {
            Some(d) => d.get_item(k),
            None => Ok(None),
        }
    };
    let mut root = Root {
        skip: true,
        method: Some(name.to_string()),
        ..Root::default()
    };
    if let Some(x) = kwarg("exp")?.filter(|x| !x.is_none()) {
        root.exp = Some(native::as_string(&x)?);
    }
    if let Some(o) = kwarg("order")?.filter(|o| !o.is_none()) {
        root.order = Some(native::parse_order(&o)?);
    }
    if let Some(st) = kwarg("style")? {
        root.bold = st.extract::<String>().is_ok_and(|s| s == "bold");
    }
    let level: i64 = printer.getattr(intern!(py, "_print_level"))?.extract()?;
    done(native::print(printer, Kind::Latex, &e, level - 1, root)?)
}

/// `_install_print_methods(cls, kind)`: makes `cls` the printer `kind`
/// (`'str'`, `'strrepr'` or `'repr'`), with its `_print_<Class>` methods.
#[pyfunction]
pub(crate) fn _install_print_methods(cls: &Bound<'_, PyType>, kind: &str) -> PyResult<()> {
    let py = cls.py();
    let k = Kind::from_name(kind)
        .ok_or_else(|| pyo3::exceptions::PyValueError::new_err(format!("no printer {kind:?}")))?;
    cls.setattr(intern!(py, "_bela_native"), kind)?;
    if let Kind::Code(class) = k {
        return super::code::install(cls, class);
    }
    let names: &[&str] = match k {
        Kind::Str => names::STR,
        Kind::Repr => names::REPR,
        Kind::Latex => latex::names::LATEX,
        Kind::Pretty => super::pretty::names::PRETTY,
        Kind::Mathml(false) => bela_printing::mathml::tags::CONTENT_METHODS,
        Kind::Mathml(true) => bela_printing::mathml::tags::PRESENTATION_METHODS,
        Kind::Smtlib => bela_printing::smtlib::printer::PY_METHODS,
        // StrPrinter's, which differ in the printer's kind.
        Kind::StrRepr | Kind::Code(_) => &[],
    };
    for name in names {
        let m = Py::new(
            py,
            PrintMethod {
                name: name.to_string(),
            },
        )?;
        cls.setattr(format!("_print_{name}").as_str(), m)?;
    }
    Ok(())
}
