//! Conversions between Python objects and `bela-polys` values.

pub mod coef;
pub mod dense;
pub mod dom;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyFloat;

pub use coef::{coef_in, coef_out, coef_out_ctx, convert_opt, convert_py, with_out_dom};
pub use dense::{Deg, Py2, Tup, dmp_in};
pub use dom::{dom_of, dom_to_py};

/// SymPy's `ninf` (`float('-inf')`), one object so `is ninf` holds.
pub fn ninf(py: Python<'_>) -> &Bound<'_, PyAny> {
    static NINF: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    NINF.get_or_init(py, || {
        PyFloat::new(py, f64::NEG_INFINITY).into_any().unbind()
    })
    .bind(py)
}
