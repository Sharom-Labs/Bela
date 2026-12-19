//! The Python classes and functions of `sympy_bela.core` the printers test
//! against, imported once.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

/// `sympy_bela.core.<module>.<name>`, cached in `cell`.
fn core_attr<'py>(
    py: Python<'py>,
    cell: &'static PyOnceLock<Py<PyAny>>,
    module: &str,
    name: &str,
) -> PyResult<Bound<'py, PyAny>> {
    cell.get_or_try_init(py, || {
        let module = py.import(format!("sympy_bela.core.{module}"))?;
        Ok::<_, PyErr>(module.getattr(name)?.unbind())
    })
    .map(|o| o.bind(py).clone())
}

macro_rules! core_classes {
    ($($fn:ident => $module:literal . $name:literal),* $(,)?) => {
        $(
            #[doc = concat!("`sympy_bela.core.", $module, ".", $name, "`.")]
            pub(crate) fn $fn(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
                static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
                core_attr(py, &CELL, $module, $name)
            }
        )*
    };
}

core_classes! {
    basic => "basic"."Basic",
    applied_undef => "function"."AppliedUndef",
    undefined_function => "function"."UndefinedFunction",
    function => "function"."Function",
    add => "add"."Add",
}
