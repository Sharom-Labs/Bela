//! `sympy.polys.solvers`: `solve_lin_sys` and `eqs_to_matrix` over
//! `bela_polys::solvers`.

use pyo3::prelude::*;

/// `RawMatrix.__init__` (deprecated): each entry as an expression, the
/// matrix's `ring` the unified domain of the entries (a poly's
/// `domain[gens]`, a domain element's parent, `ZZ` for integers, `QQ` for
/// rationals).
#[pyfunction]
fn _raw_matrix_init(m: &Bound<'_, PyAny>) -> PyResult<()> {
    crate::polys::polyoptions::invoke(
        m.py(),
        &bela_native::ops::slim_po1::slim_po1_solvers::RAW_MATRIX_INIT,
        vec![crate::native::convert::retained_value(m)],
    )?;
    Ok(())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["solve_lin_sys", "eqs_to_matrix", "sympy_eqs_to_ring"])?;
    m.add_function(wrap_pyfunction!(_raw_matrix_init, m)?)?;
    Ok(())
}
