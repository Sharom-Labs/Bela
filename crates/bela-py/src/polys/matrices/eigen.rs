//! `sympy.polys.matrices.eigen`: shared native-table bindings.
use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["dom_eigenvects", "dom_eigenvects_to_sympy"])
}
