//! Heuristic GCD: shared native operation over PolyElements.

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["heugcd"])
}
