//! `var()`: `symbols()` (a shared native operation) with each symbol bound
//! in the caller's global namespace.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

// `var(names, **args)`: `symbols(names, **args)`, each symbol (or
// function class) also bound by its name in the caller's global
// namespace.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__symbol__var!()]
#[pyfunction]
#[pyo3(signature = (names, **args))]
pub(crate) fn var<'py>(
    names: &Bound<'py, PyAny>,
    args: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = names.py();
    let made = crate::native::call(py, "symbols", &PyTuple::new(py, [names])?, args)?;
    inject(py, made.into_bound(py))
}

/// Bind `syms` (a symbol, a function class or a container of them) in
/// the global namespace of the calling Python frame.
fn inject<'py>(py: Python<'py>, syms: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    // A native function has no frame: frame 0 is the caller's.
    let globals = py
        .import("sys")?
        .call_method1("_getframe", (0,))?
        .getattr("f_globals")?;
    fn walk(globals: &Bound<'_, PyAny>, s: &Bound<'_, PyAny>) -> PyResult<()> {
        let py = s.py();
        if s.is_instance(&crate::core::classes::basic(py)?)? {
            globals.set_item(s.getattr("name")?, s)
        } else if s.is_instance(&crate::core::classes::function_class(py)?)? {
            globals.set_item(s.getattr("__name__")?, s)
        } else {
            for i in s.try_iter()? {
                walk(globals, &i?)?;
            }
            Ok(())
        }
    }
    walk(&globals, &syms)?;
    Ok(syms)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(var, m)?)?;
    Ok(())
}
