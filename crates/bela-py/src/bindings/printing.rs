//! printing adapter support.

use crate::*;

/// `sstr(e)` at nesting `level`, with SymPy's `full_prec` (None is "auto").
#[pyfunction]
#[pyo3(signature = (e, level=0, full_prec=None))]
pub(crate) fn str_with(e: PyRef<'_, PyExpr>, level: u32, full_prec: Option<bool>) -> String {
    bela_core::display::to_str_with(&e.inner, level, full_prec)
}

/// `srepr(e)`: the expression as SymPy's `srepr` prints it.
#[pyfunction]
pub(crate) fn srepr(x: &Bound<'_, PyAny>) -> PyResult<String> {
    let s = bela_core::display::srepr(&require(x)?);
    take_callback_error()?;
    Ok(s)
}
