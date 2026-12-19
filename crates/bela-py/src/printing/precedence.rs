//! Runtime precedence metadata tables.
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_core::display::precedence as prec;

/// `PRECEDENCE`, `PRECEDENCE_VALUES` and `PRECEDENCE_TRADITIONAL`, and
/// the names of the classes with precedence functions.
type Tables<'py> = (
    Bound<'py, PyDict>,
    Bound<'py, PyDict>,
    Bound<'py, PyDict>,
    Vec<&'static str>,
);

/// The precedence tables, for `sympy_bela.printing.precedence`.
#[pyfunction]
pub(crate) fn _precedence_tables(py: Python<'_>) -> PyResult<Tables<'_>> {
    let table = |entries: &[&[(&str, u32)]]| -> PyResult<Bound<'_, PyDict>> {
        let d = PyDict::new(py);
        for part in entries {
            for (k, v) in *part {
                d.set_item(k, v)?;
            }
        }
        Ok(d)
    };
    Ok((
        table(&[prec::PRECEDENCE])?,
        table(&[prec::PRECEDENCE_VALUES])?,
        table(&[prec::PRECEDENCE, prec::TRADITIONAL_EXTRA])?,
        prec::PRECEDENCE_FUNCTIONS.to_vec(),
    ))
}
