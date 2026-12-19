//! `sympy.simplify.ratsimp.ratsimpmodprime`, registered in
//! `sympy_bela._sympy_bela.simplify` (the shared native operation).

use pyo3::prelude::*;

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["ratsimpmodprime"])
}
