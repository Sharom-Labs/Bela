//! Binding-only codec for the Python nonzero iterator view.
//! Structural, predicate and kind policies live in native-matrices/slim_ma1.
use super::dense::{Flat, mat};
use crate::Out;
use pyo3::prelude::*;

#[pyfunction]
fn _mat_nonzero_view(a: Flat<'_>) -> PyResult<(&'static str, Vec<Out>)> {
    let m = mat(&a)?;
    Ok((
        m.nonzero_iterator_name(),
        m.stored_items().map(|(_, e)| Out(e.clone())).collect(),
    ))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_mat_nonzero_view, m)?)?;
    Ok(())
}
