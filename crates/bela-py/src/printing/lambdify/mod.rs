//! `lambdify`'s code generation for Python: the generated function's
//! source (SymPy's `_EvaluatorPrinter`), `lambdastr`, the docstring, the
//! module tables and the printer choice, and `_imp_namespace`. Running
//! the generated source stays in `bela/utilities/lambdify.py`.
//!
//! - [`source`]: `_EvaluatorPrinter.doprint` and its argument handling.
//! - [`lambdastr`](mod@lambdastr): `lambdastr`.
//! - [`modules`]: the module namespaces' tables, the printer choice, the
//!   docstring and `_imp_namespace`.

mod lambdastr;
mod modules;
mod source;

use pyo3::prelude::*;

/// The Python classes and functions the generation uses.
pub(crate) struct Names<'py> {
    pub basic: Bound<'py, PyAny>,
    pub expr: Bound<'py, PyAny>,
    pub dummy: Bound<'py, PyAny>,
    pub function: Bound<'py, PyAny>,
    pub derivative: Bound<'py, PyAny>,
    pub matrix_base: Bound<'py, PyAny>,
    pub sympify: Bound<'py, PyAny>,
}

impl<'py> Names<'py> {
    pub fn new(py: Python<'py>) -> PyResult<Names<'py>> {
        let core = py.import("sympy_bela.core")?;
        Ok(Names {
            basic: core.getattr("Basic")?,
            expr: core.getattr("Expr")?,
            dummy: core.getattr("Dummy")?,
            function: core.getattr("Function")?,
            derivative: core.getattr("Derivative")?,
            matrix_base: py
                .import("sympy_bela.matrices.matrixbase")?
                .getattr("MatrixBase")?,
            sympify: core.getattr("sympify")?,
        })
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(source::_lambdify_source, m)?)?;
    m.add_function(wrap_pyfunction!(lambdastr::_lambdastr, m)?)?;
    modules::register(m)
}
