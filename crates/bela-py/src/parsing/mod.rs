//! `sympy.parsing` front ends other than the token-transformation parser:
//! Maxima syntax, the Python-AST parser and the LaTeX entry point.
mod ast_parser;
mod latex;
mod mathematica;
mod maxima;
mod sympy_parser;
use pyo3::prelude::*;

type Obj<'py> = Bound<'py, PyAny>;

fn sy<'py>(py: Python<'py>, name: &str) -> PyResult<Obj<'py>> {
    PyModule::import(py, "sympy_bela.sympy")?.getattr(name)
}
fn re(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    PyModule::import(py, "re")
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    sympy_parser::register(m)?;
    maxima::register(m)?;
    ast_parser::register(m)?;
    latex::register(m)?;
    mathematica::register(m)?;
    Ok(())
}
