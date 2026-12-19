//! `PythonPrinter` and `python(expr)`: the expression as Python code
//! that builds it, after the lines defining its symbols and functions.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

/// `PythonPrinter.__init__`: the printer's settings, and the lists of the
/// symbols and functions printed.
pub(crate) fn init(
    printer: &Bound<'_, PyAny>,
    settings: Option<&Bound<'_, PyAny>>,
) -> PyResult<()> {
    let py = printer.py();
    crate::printing::printer::_printer_init(printer, settings)?;
    printer.setattr("symbols", PyList::empty(py))?;
    printer.setattr("functions", PyList::empty(py))
}

/// The class's `_default_settings` (`ReprPrinter`'s).
pub(crate) fn default_settings(d: &Bound<'_, PyDict>) -> PyResult<()> {
    d.clear();
    d.set_item("order", d.py().None())?;
    d.set_item("perm_cyclic", true)
}
