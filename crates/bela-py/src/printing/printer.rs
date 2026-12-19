//! The rest of SymPy's `Printer` base class: settings (per printer class,
//! with the global settings of `init_printing`), the term order of sums,
//! `printer_context` and the `print_function` decorator.

use pyo3::exceptions::{PyAssertionError, PyAttributeError, PyTypeError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
use bela_core::display::order::compare_pretty;

use super::classes;
use super::native::{native_expr, overrides};
use crate::{Out, require};

/// `Printer._get_initial_settings()`: the class's defaults, overridden by
/// the global settings it knows.
#[pyfunction]
pub(crate) fn _printer_initial_settings<'py>(
    cls: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let defaults = cls.getattr(intern!(py, "_default_settings"))?;
    let settings = defaults.call_method0(intern!(py, "copy"))?;
    let global = cls
        .getattr(intern!(py, "_global_settings"))?
        .cast_into::<PyDict>()?;
    for (k, v) in global.iter() {
        if defaults.contains(&k)? {
            settings.set_item(k, v)?;
        }
    }
    Ok(settings)
}

/// `Printer.__init__(settings)`.
#[pyfunction]
#[pyo3(signature = (printer, settings=None))]
pub(crate) fn _printer_init(
    printer: &Bound<'_, PyAny>,
    settings: Option<&Bound<'_, PyAny>>,
) -> PyResult<()> {
    let py = printer.py();
    printer.setattr(intern!(py, "_str"), py.get_type::<pyo3::types::PyString>())?;
    let s = printer.call_method0(intern!(py, "_get_initial_settings"))?;
    printer.setattr(intern!(py, "_settings"), &s)?;
    printer.setattr(intern!(py, "_context"), PyDict::new(py))?;
    if let Some(given) = settings.filter(|s| !s.is_none()) {
        s.call_method1(intern!(py, "update"), (given,))?;
        let defaults = printer.getattr(intern!(py, "_default_settings"))?;
        if s.len()? > defaults.len()? {
            for key in s.try_iter()? {
                let key = key?;
                if !defaults.contains(&key)? {
                    return Err(PyTypeError::new_err(format!(
                        "Unknown setting '{}'.",
                        key.str()?
                    )));
                }
            }
        }
    }
    printer.setattr(intern!(py, "_print_level"), 0)
}

/// `Printer.set_global_settings(**settings)`: the settings that aren't
/// None, for every printer.
#[pyfunction]
pub(crate) fn _printer_set_global_settings(
    cls: &Bound<'_, PyAny>,
    settings: &Bound<'_, PyDict>,
) -> PyResult<()> {
    let global = cls.getattr(intern!(cls.py(), "_global_settings"))?;
    for (k, v) in settings.iter() {
        if !v.is_none() {
            global.set_item(k, v)?;
        }
    }
    Ok(())
}

/// `Printer.order`: the `order` setting.
#[pyfunction]
pub(crate) fn _printer_order<'py>(printer: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let settings = printer.getattr(intern!(printer.py(), "_settings"))?;
    match settings.get_item("order") {
        Ok(v) => Ok(v),
        Err(_) => Err(PyAttributeError::new_err("No order defined.")),
    }
}

/// `Printer._compare_pretty(a, b)`: -1, 0 or 1 as `a` sorts before, with
/// or after `b` in the `'old'` order.
#[pyfunction]
pub(crate) fn _printer_compare_pretty(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<i8> {
    Ok(compare_pretty(&require(a)?, &require(b)?) as i8)
}

/// `Printer._as_ordered_terms(expr, order=None)`: the terms of a sum in
/// the given order, else the printer's.
#[pyfunction]
#[pyo3(signature = (printer, expr, order=None))]
pub(crate) fn _printer_ordered_terms<'py>(
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    order: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = printer.py();
    let order = match order {
        Some(o) if o.is_truthy()? => o.clone(),
        _ => printer.getattr(intern!(py, "order"))?,
    };
    if order.eq("none")? {
        return Ok(PyList::new(
            py,
            expr.getattr(intern!(py, "args"))?
                .try_iter()?
                .collect::<PyResult<Vec<_>>>()?,
        )?
        .into_any());
    }
    if !order.eq("old")? {
        let kwargs = PyDict::new(py);
        kwargs.set_item("order", order)?;
        return expr.call_method(intern!(py, "as_ordered_terms"), (), Some(&kwargs));
    }
    let terms = classes::add(py)?.call_method1(intern!(py, "make_args"), (expr,))?;
    let natives: Option<Vec<_>> = terms
        .try_iter()?
        .map(|t| t.ok().and_then(|t| native_expr(&t)))
        .collect();
    match natives {
        Some(mut natives) if !overrides(&printer.get_type())?.compare => {
            natives.sort_by(compare_pretty);
            Ok(PyList::new(py, natives.into_iter().map(Out))?.into_any())
        }
        _ => {
            let key = py
                .import("functools")?
                .getattr("cmp_to_key")?
                .call1((printer.getattr(intern!(py, "_compare_pretty"))?,))?;
            let kwargs = PyDict::new(py);
            kwargs.set_item("key", key)?;
            py.import("builtins")?
                .getattr("sorted")?
                .call((terms,), Some(&kwargs))
        }
    }
}

// `printer_context(printer, **kwargs)`: a context in which the printer's
// `_context` has the given entries. A function, as SymPy's
// `@contextmanager` is.
#[doc = ""]
#[pyfunction]
#[pyo3(signature = (printer, **kwargs))]
pub(crate) fn printer_context(printer: Py<PyAny>, kwargs: Option<Py<PyDict>>) -> PrinterContext {
    PrinterContext::new(printer, kwargs)
}

/// The context manager `printer_context` returns.
#[pyclass(module = "sympy_bela.printing.printer", name = "_PrinterContext")]
pub(crate) struct PrinterContext {
    printer: Py<PyAny>,
    kwargs: Option<Py<PyDict>>,
    original: Option<Py<PyAny>>,
}

#[pymethods]
impl PrinterContext {
    #[new]
    #[pyo3(signature = (printer, **kwargs))]
    fn new(printer: Py<PyAny>, kwargs: Option<Py<PyDict>>) -> PrinterContext {
        PrinterContext {
            printer,
            kwargs,
            original: None,
        }
    }

    fn __enter__(&mut self, py: Python<'_>) -> PyResult<()> {
        let context = self.printer.bind(py).getattr(intern!(py, "_context"))?;
        self.original = Some(context.call_method0(intern!(py, "copy"))?.unbind());
        if let Some(k) = &self.kwargs {
            context.call_method1(intern!(py, "update"), (k.bind(py),))?;
        }
        Ok(())
    }

    #[pyo3(signature = (*_args))]
    fn __exit__(&mut self, py: Python<'_>, _args: &Bound<'_, PyTuple>) -> PyResult<bool> {
        if let Some(o) = self.original.take() {
            self.printer.bind(py).setattr(intern!(py, "_context"), o)?;
        }
        Ok(false)
    }
}

/// `inspect.Parameter` is immutable, but its default may be mutable. Keep
/// the original default object, and reuse a parameter only by identity.
struct SettingParameter {
    name: Py<PyAny>,
    default: Py<PyAny>,
    parameter: Py<PyAny>,
}

struct SettingParameters {
    constructor: Py<PyAny>,
    kind: Py<PyAny>,
    entries: Vec<SettingParameter>,
}

/// A printing function whose signature lists the printer's settings as
/// keyword arguments, in place of `**settings` (SymPy's `_PrintFunction`).
#[pyclass(dict, module = "sympy_bela.printing.printer", name = "_PrintFunction")]
pub(crate) struct PrintFunction {
    wrapped: Py<PyAny>,
    print_cls: Py<PyAny>,
    /// The parameters before `**settings`.
    params: Py<PyList>,
    /// Only the most recent settings are retained; globals and class
    /// defaults are still read on every signature request.
    setting_params: std::sync::Mutex<Option<SettingParameters>>,
}

#[pymethods]
impl PrintFunction {
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.wrapped.bind(py).call(args, kwargs)
    }

    fn __reduce__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.wrapped.bind(py).getattr(intern!(py, "__qualname__"))
    }

    #[getter]
    fn __signature__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let inspect = py.import("inspect")?;
        let parameter = inspect.getattr(intern!(py, "Parameter"))?;
        let keyword_only = parameter.getattr(intern!(py, "KEYWORD_ONLY"))?;
        let mut params: Vec<_> = self.params.bind(py).iter().collect();
        // Release the lock before calling Python: custom printer settings
        // or a replaced inspect constructor may re-enter introspection.
        let cached = self.setting_params.lock().unwrap().take();
        let cached = cached
            .filter(|c| c.constructor.bind(py).is(&parameter) && c.kind.bind(py).is(&keyword_only));
        let mut entries = Vec::new();
        let settings = self
            .print_cls
            .bind(py)
            .call_method0(intern!(py, "_get_initial_settings"))?;
        for kv in settings.call_method0(intern!(py, "items"))?.try_iter()? {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = kv?.extract()?;
            let previous = cached.as_ref().and_then(|c| {
                c.entries
                    .iter()
                    .find(|e| e.name.bind(py).is(&k) && e.default.bind(py).is(&v))
            });
            let p = if let Some(previous) = previous {
                previous.parameter.bind(py).clone()
            } else {
                let kwargs = PyDict::new(py);
                kwargs.set_item(intern!(py, "default"), &v)?;
                parameter.call((&k, &keyword_only), Some(&kwargs))?
            };
            params.push(p.clone());
            entries.push(SettingParameter {
                name: k.unbind(),
                default: v.unbind(),
                parameter: p.unbind(),
            });
        }
        let previous = self
            .setting_params
            .lock()
            .unwrap()
            .replace(SettingParameters {
                constructor: parameter.unbind(),
                kind: keyword_only.unbind(),
                entries,
            });
        drop(previous);
        let signature = inspect.getattr(intern!(py, "Signature"))?;
        let annotations = self.wrapped.bind(py).getattr("__annotations__")?;
        let ret = annotations.call_method1("get", ("return", signature.getattr("empty")?))?;
        let kwargs = PyDict::new(py);
        kwargs.set_item(intern!(py, "parameters"), PyList::new(py, params)?)?;
        kwargs.set_item("return_annotation", ret)?;
        signature.call((), Some(&kwargs))
    }
}

/// The decorator `print_function(print_cls)` returns.
#[pyclass(frozen, module = "sympy_bela.printing.printer")]
pub(crate) struct PrintFunctionDecorator {
    print_cls: Py<PyAny>,
}

#[pymethods]
impl PrintFunctionDecorator {
    fn __call__<'py>(&self, f: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = f.py();
        let params = PyList::new(
            py,
            py.import("inspect")?
                .call_method1("signature", (f,))?
                .getattr("parameters")?
                .call_method0("values")?
                .try_iter()?
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        let last = params.call_method1("pop", (-1,))?;
        let var_keyword = py
            .import("inspect")?
            .getattr("Parameter")?
            .getattr("VAR_KEYWORD")?;
        if !last.getattr("kind")?.eq(var_keyword)? {
            return Err(PyAssertionError::new_err(
                "a printing function takes **settings last",
            ));
        }
        let pf = Bound::new(
            py,
            PrintFunction {
                wrapped: f.clone().unbind(),
                print_cls: self.print_cls.clone_ref(py),
                params: params.unbind(),
                setting_params: Default::default(),
            },
        )?;
        py.import("functools")?
            .call_method1("update_wrapper", (&pf, f))?;
        Ok(pf.into_any())
    }
}

// `print_function(print_cls)`: a decorator giving a printing function the
// printer's settings as its signature.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__printing__printer__print_function!()]
#[pyfunction]
pub(crate) fn print_function(print_cls: Py<PyAny>) -> PrintFunctionDecorator {
    PrintFunctionDecorator { print_cls }
}
