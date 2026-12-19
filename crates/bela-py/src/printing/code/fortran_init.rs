//! `FCodePrinter`'s class attributes, `__init__`, settings and the name
//! mangling state it keeps across calls, and its layout helpers.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};
use bela_code_printing::code::Class;
use bela_code_printing::code::State;

/// `FCodePrinter`'s additions to `CodePrinter._default_settings`.
pub(crate) fn default_settings(d: &Bound<'_, PyDict>) -> PyResult<()> {
    let py = d.py();
    d.set_item("precision", 17)?;
    d.set_item("user_functions", PyDict::new(py))?;
    d.set_item("source_format", "fixed")?;
    d.set_item("contract", true)?;
    d.set_item("standard", 77)?;
    d.set_item("name_mangling", true)
}

pub(crate) fn set_class_attrs(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    cls.setattr("language", "Fortran")?;
    cls.setattr("printmethod", "_fcode")?;
    let rel = PyDict::new(py);
    rel.set_item("!=", "/=")?;
    cls.setattr("_relationals", rel)?;
    super::type_tables::set_class_attrs(cls, Class::Fortran)
}

pub(crate) fn load_state(printer: &Bound<'_, PyAny>, state: &mut State) -> PyResult<()> {
    let value = crate::native::convert::retained_value(printer);
    crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_state::load_fortran(c, &value, state)
    })
}
