//! `sympy.polys.constructor`: `construct_domain` is the shared native
//! operation (`bela_native::ops::polys::constructors`).

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["construct_domain"])
}
