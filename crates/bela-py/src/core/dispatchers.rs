//! SymPy's operator dispatchers: `AssocOpDispatcher` (`add`, `mul`),
//! picking the class that performs an associative operation from the
//! `_<name>_handler` of each argument by registered binary priority, and
//! the handler properties of `Expr`.

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple, PyType};

use super::classes;
use super::sympify::sympify_strict;

fn new_dispatcher<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    py.import("sympy_bela.multipledispatch")?
        .getattr("Dispatcher")?
        .call1((name,))
}

/// SymPy's `AssocOpDispatcher(name, doc=None)`: calls with arguments of
/// different handler classes (`arg._<name>_handler`) are performed by the
/// class registered for them (`register_handlerclass`).
#[pyclass(module = "sympy_bela.core.operations", name = "AssocOpDispatcher")]
pub(crate) struct AssocOpDispatcher {
    #[pyo3(get)]
    name: Py<PyAny>,
    #[pyo3(get)]
    doc: Py<PyAny>,
    #[pyo3(get)]
    handlerattr: Py<PyString>,
    #[pyo3(get)]
    _dispatcher: Py<PyAny>,
}

impl AssocOpDispatcher {
    fn select<'py>(
        &self,
        py: Python<'py>,
        handlers: &[Bound<'py, PyAny>],
    ) -> PyResult<Bound<'py, PyAny>> {
        let not_type = |h: &Bound<'py, PyAny>| -> PyResult<PyErr> {
            Ok(PyRuntimeError::new_err(format!(
                "Handler {} is not a type.",
                h.repr()?
            )))
        };
        let mut handler: Option<Bound<'py, PyAny>> = None;
        for typ in handlers {
            if !typ.is_instance_of::<PyType>() {
                return Err(not_type(typ)?);
            }
            handler = Some(match handler {
                None => typ.clone(),
                Some(prev) => {
                    let h = self
                        ._dispatcher
                        .bind(py)
                        .call_method1("dispatch", (&prev, typ))?;
                    if !h.is_instance_of::<PyType>() {
                        return Err(PyRuntimeError::new_err(format!(
                            "Dispatcher for {} and {} must return a type, but got {}",
                            prev.repr()?,
                            typ.repr()?,
                            h.repr()?
                        )));
                    }
                    h
                }
            });
        }
        handler.ok_or_else(|| PyRuntimeError::new_err("no handlers"))
    }
}

/// The distinct handlers of `items`, in order (SymPy's frozenset).
fn distinct<'py>(items: impl IntoIterator<Item = Bound<'py, PyAny>>) -> Vec<Bound<'py, PyAny>> {
    let mut out: Vec<Bound<'py, PyAny>> = vec![];
    for h in items {
        if !out.iter().any(|o| o.is(&h)) {
            out.push(h);
        }
    }
    out
}

#[pymethods]
impl AssocOpDispatcher {
    #[new]
    #[pyo3(signature = (name, doc=None))]
    fn new(py: Python<'_>, name: Bound<'_, PyAny>, doc: Option<Py<PyAny>>) -> PyResult<Self> {
        let n = name.str()?.to_string();
        Ok(AssocOpDispatcher {
            handlerattr: PyString::new(py, &format!("_{n}_handler")).unbind(),
            _dispatcher: new_dispatcher(py, &n)?.unbind(),
            name: name.unbind(),
            doc: doc.unwrap_or_else(|| py.None()),
        })
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!("<dispatched {}>", self.name.bind(py).str()?))
    }

    /// Register the handler class `typ` for the two `classes`, in both
    /// orders.
    #[pyo3(signature = (classes, typ, on_ambiguity=None))]
    fn register_handlerclass(
        &self,
        classes: &Bound<'_, PyAny>,
        typ: &Bound<'_, PyAny>,
        on_ambiguity: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let py = classes.py();
        let cs: Vec<Bound<'_, PyAny>> = classes.try_iter()?.collect::<PyResult<_>>()?;
        let sig = || -> PyResult<String> {
            Ok(cs
                .iter()
                .map(|c| Ok(c.getattr("__name__")?.str()?.to_string()))
                .collect::<PyResult<Vec<_>>>()?
                .join(", "))
        };
        if cs.len() != 2 {
            return Err(PyRuntimeError::new_err(format!(
                "Only binary dispatch is supported, but got {} types: <{}>.",
                cs.len(),
                sig()?
            )));
        }
        if cs[0].is(&cs[1]) {
            return Err(PyRuntimeError::new_err(format!(
                "Duplicate types <{}> cannot be dispatched.",
                sig()?
            )));
        }
        let kw = PyDict::new(py);
        match on_ambiguity {
            Some(f) => kw.set_item("on_ambiguity", f)?,
            None => kw.set_item(
                "on_ambiguity",
                py.import("sympy_bela.multipledispatch.dispatcher")?
                    .getattr("ambiguity_register_error_ignore_dup")?,
            )?,
        }
        let d = self._dispatcher.bind(py);
        d.call_method("add", (PyTuple::new(py, [&cs[0], &cs[1]])?, typ), Some(&kw))?;
        d.call_method("add", (PyTuple::new(py, [&cs[1], &cs[0]])?, typ), Some(&kw))?;
        Ok(())
    }

    /// The class performing the operation for the handler classes
    /// `handlers`.
    fn dispatch<'py>(&self, handlers: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let hs = distinct(handlers.try_iter()?.collect::<PyResult<Vec<_>>>()?);
        self.select(handlers.py(), &hs)
    }

    /// The operation of `args` (sympified unless `_sympify=False`) by the
    /// class their handlers select.
    #[pyo3(signature = (*args, _sympify=true, **kwargs))]
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        _sympify: bool,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        let args: Vec<Bound<'py, PyAny>> = if _sympify {
            args.iter()
                .map(|a| sympify_strict(&a))
                .collect::<PyResult<_>>()?
        } else {
            args.iter().collect()
        };
        let attr = self.handlerattr.bind(py);
        let hs = distinct(
            args.iter()
                .map(|a| a.getattr(attr))
                .collect::<PyResult<Vec<_>>>()?,
        );
        let handler = self.select(py, &hs)?;
        let kw = match kwargs {
            Some(k) => k.copy()?,
            None => PyDict::new(py),
        };
        kw.set_item("_sympify", false)?;
        handler.call(PyTuple::new(py, args)?, Some(&kw))
    }
}

/// `Expr._add_handler`: `Add`.
#[pyfunction]
fn _add_handler<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    classes::add(e.py())
}

/// `Expr._mul_handler`: `Mul`.
#[pyfunction]
fn _mul_handler<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    classes::mul(e.py())
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<AssocOpDispatcher>()?;
    m.add_function(wrap_pyfunction!(_add_handler, m)?)?;
    m.add_function(wrap_pyfunction!(_mul_handler, m)?)?;
    Ok(())
}
