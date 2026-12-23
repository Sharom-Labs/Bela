//! `sympy_bela._sympy_bela.multipledispatch.core`: the `dispatch` decorator, which
//! collects implementations by function name into dispatchers.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple};

use super::dispatcher::{Dispatcher, MethodDispatcher};

static GLOBAL_NAMESPACE: PyOnceLock<Py<PyDict>> = PyOnceLock::new();

pub(crate) fn global_namespace(py: Python<'_>) -> &Bound<'_, PyDict> {
    GLOBAL_NAMESPACE
        .get_or_init(py, || PyDict::new(py).unbind())
        .bind(py)
}

// Is `func` a method? It is decorated while its class body runs, before
// the class exists, so the only sign is a parameter called `self`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__core__ismethod!()]
#[pyfunction]
fn ismethod(func: &Bound<'_, PyAny>) -> PyResult<bool> {
    let sig = func
        .py()
        .import("inspect")?
        .call_method1("signature", (func,))?;
    Ok(!sig
        .getattr("parameters")?
        .call_method1("get", ("self",))?
        .is_none())
}

/// The decorator `dispatch(*types)` returns.
#[pyclass(module = "sympy_bela.multipledispatch.core")]
struct Dispatch {
    types: Py<PyTuple>,
    namespace: Py<PyAny>,
    on_ambiguity: Option<Py<PyAny>>,
}

#[pymethods]
impl Dispatch {
    /// Add `func` to the dispatcher of its name: for a method the one in
    /// the class body being run, else the one in the namespace (created
    /// when missing). Returns the dispatcher.
    fn __call__<'py>(&self, func: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = func.py();
        let name = func.getattr("__name__")?;
        let dispatcher = if ismethod(func)? {
            // No Python frame is pushed for this call: the running one is the
            // class body applying the decorator.
            let made = match crate::frames::running_frame(py) {
                Some(body) => Some(body.getattr("f_locals")?.call_method1("get", (&name,))?),
                None => None,
            };
            match made {
                Some(d) if !d.is_none() => d,
                _ => {
                    Bound::new(py, MethodDispatcher::create(py, name.clone().unbind())?)?.into_any()
                }
            }
        } else {
            let ns = self.namespace.bind(py);
            if !ns.contains(&name)? {
                ns.set_item(
                    &name,
                    Bound::new(py, Dispatcher::create(py, name.clone().unbind()))?,
                )?;
            }
            ns.get_item(&name)?
        };
        let kwargs = PyDict::new(py);
        if let Some(f) = &self.on_ambiguity {
            kwargs.set_item("on_ambiguity", f)?;
        }
        dispatcher.call_method("add", (self.types.bind(py), func), Some(&kwargs))?;
        Ok(dispatcher)
    }
}

// A decorator dispatching on the types of the positional arguments.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__multipledispatch__core__dispatch!()]
#[pyfunction]
#[pyo3(signature = (*types, namespace=None, on_ambiguity=None))]
fn dispatch(
    py: Python<'_>,
    types: Py<PyTuple>,
    namespace: Option<Py<PyAny>>,
    on_ambiguity: Option<Py<PyAny>>,
) -> Dispatch {
    let namespace = namespace.unwrap_or_else(|| global_namespace(py).clone().into_any().unbind());
    Dispatch {
        types,
        namespace,
        on_ambiguity,
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("global_namespace", global_namespace(m.py()))?;
    m.add_function(wrap_pyfunction!(dispatch, m)?)?;
    m.add_function(wrap_pyfunction!(ismethod, m)?)?;
    Ok(())
}
