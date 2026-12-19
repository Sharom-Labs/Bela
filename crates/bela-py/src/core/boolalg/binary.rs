//! `Boolean.binary_symbols`: the symbols of a proposition that can only
//! be true or false.

use pyo3::prelude::*;
use pyo3::types::PySet;

/// `e.binary_symbols`: a symbol is its own; `Eq`/`Ne` of a symbol and
/// `true` or `false` give that symbol, other relations none; `Contains`
/// gives those of its set's elements, any other proposition those of its
/// arguments.
#[pyfunction]
fn binary_symbols<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PySet>> {
    crate::native::slim_co2::operation(e.py(), "Boolean.binary_symbols", [e.clone()], None)?
        .cast_into()
        .map_err(Into::into)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(binary_symbols, m)?)
}
