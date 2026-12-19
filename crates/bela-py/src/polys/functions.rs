//! `PolynomialError` on `sympy_bela._sympy_bela.polys.polytools`. (The
//! function-level polytools are table operations: `bela_native`.)

use pyo3::prelude::*;

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "PolynomialError",
        m.py().get_type::<crate::PolynomialError>(),
    )?;
    Ok(())
}
