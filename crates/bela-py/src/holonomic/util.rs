//! Expression helpers of the holonomic algorithms.

use pyo3::prelude::*;
use pyo3::types::PyList;
use bela_core::Expr;

pub(crate) use bela_holonomic::util::int;
use bela_holonomic::{Base, Dup};

use crate::Out;

/// `sympify(o)`.
pub(crate) fn sympify(o: &Bound<'_, PyAny>) -> PyResult<Expr> {
    crate::core::sympify::sympify_expr(o)
}

/// An expression as a Python object.
pub(crate) fn py_expr<'py>(py: Python<'py>, e: &Expr) -> PyResult<Bound<'py, PyAny>> {
    Out(e.clone()).into_pyobject(py)
}

/// The `bela` module.
pub(crate) fn sym(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    PyModule::import(py, "sympy_bela.sympy")
}

/// `sstr(o)`.
pub(crate) fn sstr(o: &Bound<'_, PyAny>) -> PyResult<String> {
    sym(o.py())?.getattr("sstr")?.call1((o,))?.extract()
}

/// A Python list of expressions.
pub(crate) fn py_list<'py>(py: Python<'py>, v: &[Expr]) -> PyResult<Bound<'py, PyList>> {
    let items: Vec<Bound<'py, PyAny>> =
        v.iter().map(|e| py_expr(py, e)).collect::<PyResult<_>>()?;
    PyList::new(py, items)
}

/// The base ring element of a Python object: a ring element converted
/// into the ring, anything else through `from_sympy(sympify(o))`.
pub(crate) fn coerce(b: &Base, o: &Bound<'_, PyAny>) -> PyResult<Dup> {
    if o.cast::<crate::polys::polyclasses::PyDMP>().is_ok() {
        return Ok(match crate::polys::conv::convert_py(o, &b.ring)? {
            bela_polys::domain::Coef::Poly(p) => match p.to_dense() {
                bela_polys::densebasic::Dmp::L(v) => v,
                bela_polys::densebasic::Dmp::N(_) => unreachable!("univariate"),
            },
            c if c.is_zero() => vec![],
            c => vec![c],
        });
    }
    b.from_sympy(&sympify(o)?).map_err(super::errors::herr)
}
