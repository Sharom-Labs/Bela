//! The decompositions of `Expr`: `as_independent`, `args_cnc`,
//! `as_powers_dict`, `as_coefficients_dict` and `primitive` (`has_free`,
//! `has_xfree` and `as_coeff_add` are shared native operations).

use pyo3::prelude::*;
use pyo3::types::PyTuple;

/// `e.as_coefficients_dict(*syms)`: `{term: coefficient}`, the terms
/// depending on `syms` if given (the rest as the coefficient of 1).
#[pyfunction]
fn as_coefficients_dict<'py>(
    e: &Bound<'py, PyAny>,
    syms: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(
        e.py(),
        "Expr.as_coefficients_dict",
        std::iter::once(e.clone()).chain(syms.iter()),
        None,
    )
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(as_coefficients_dict, m)?)?;
    Ok(())
}
