//! `sympy.core.expr`: the generic methods of `Expr` that SymPy defines in
//! Python: the decompositions (`as_independent`, `args_cnc`, `coeff`,
//! `as_coefficients_dict`, ...), `extract_additively`, and the numeric
//! conversions (`round`, `float()`, `int()`, `evalf`'s arguments).
//!
//! They work on the Python objects, calling the methods the classes
//! define (a subclass's `as_coeff_Mul`, `coeff`, ... win), as SymPy's do.
//! Each function takes the instance first, as the method it implements;
//! `python/sympy_bela/core/expr.py` binds them to the classes.

use pyo3::prelude::*;
use pyo3::types::PyTuple;

mod coeff;
mod decompose;
mod equals;
mod noattr;
pub(crate) mod numeric;
pub(crate) mod ops;
mod series;
mod unevaluated;

use crate::core::classes;

/// `Cls(*items)`.
pub(crate) fn build<'py>(
    cls: Bound<'py, PyAny>,
    items: impl IntoIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let items: Vec<_> = items.into_iter().collect();
    cls.call1(PyTuple::new(py, items)?)
}

/// `Add(*items)`.
pub(crate) fn add_of<'py>(
    py: Python<'py>,
    items: impl IntoIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    build(classes::add(py)?, items)
}

/// Whether `e`'s class keeps `Expr`'s method `name` (doesn't override
/// it), so the native implementation can be called directly.
pub(crate) fn inherits(
    e: &Bound<'_, PyAny>,
    name: &Bound<'_, pyo3::types::PyString>,
) -> PyResult<bool> {
    let py = e.py();
    Ok(e.get_type()
        .getattr(name)?
        .is(classes::expr(py)?.getattr(name)?))
}

/// `S.<name>`.
pub(crate) fn s<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    classes::s(py, name)
}

/// `f(e)` for the built-in function named `name` (`Abs`, `conjugate`,
/// `transpose`, `adjoint`), as its class builds it: evaluated unless
/// evaluation is off. `Expr.__abs__`, `conjugate()`, ... call it.
#[pyfunction]
fn apply(name: &str, e: &Bound<'_, PyAny>) -> PyResult<crate::Out> {
    let e = vec![crate::require(e)?];
    if !crate::evaluating() {
        return crate::raw_of(name, e);
    }
    let f = bela_core::Func::from_name(name).ok_or_else(|| {
        pyo3::exceptions::PyValueError::new_err(format!("unknown function {name:?}"))
    })?;
    crate::ctx().func(f, &e).map(crate::Out).map_err(crate::err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(apply, m)?)?;
    coeff::register(m)?;
    decompose::register(m)?;
    numeric::register(m)?;
    equals::register(m)?;
    noattr::register(m)?;
    ops::register(m)?;
    series::register(m)?;
    unevaluated::register(m)?;
    Ok(())
}
