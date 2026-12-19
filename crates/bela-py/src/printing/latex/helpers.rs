//! Python-only base-printer callback boundary; helper policies live in native ops.
use super::super::native::as_string;
use pyo3::prelude::*;

/// Keep the base printer's Python subclass dispatch, then delimit in the kernel.
#[pyfunction]
fn _latex_doprint(printer: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<String> {
    let py = printer.py();
    let tex = as_string(&super::super::dispatch::_printer_doprint(printer, expr)?)?;
    crate::printing::slim_pr2::call(
        py,
        "slim_pr2.latex.decorate",
        vec![
            printer.clone().unbind(),
            tex.into_pyobject(py)?.into_any().unbind(),
        ],
        None,
    )?
    .extract()
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_latex_doprint, m)?)?;
    let latex = PyModule::new(m.py(), "latex")?;
    m.add("_latex", latex)?;
    Ok(())
}
