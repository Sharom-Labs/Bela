//! `sympy.polys.polyfuncs`: `horner`, `symmetrize`, `viete`,
//! `interpolate` and `rational_interpolate` are table operations
//! (`bela_native`).

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "horner",
            "symmetrize",
            "viete",
            "interpolate",
            "rational_interpolate",
        ],
    )?;
    Ok(())
}
