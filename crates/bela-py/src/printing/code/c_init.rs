//! The C printers' class attributes, `__init__` and the settings read
//! from their instances (`_ns`, `standard`, `math_macros`).

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyTuple, PyType};
use bela_code_printing::code::Class;
use bela_code_printing::code::c;

/// The C printers' additions to `CodePrinter._default_settings`.
pub(crate) fn default_settings(d: &Bound<'_, PyDict>) -> PyResult<()> {
    let py = d.py();
    d.set_item("precision", 17)?;
    d.set_item("user_functions", PyDict::new(py))?;
    d.set_item("contract", true)?;
    d.set_item("dereference", PySet::empty(py)?)?;
    d.set_item("error_on_reserved", false)
}

/// `known_functions_C89["Abs"]`: `fabs` for a non-integer, `abs` for an
/// integer.
fn abs_entry(py: Python<'_>) -> PyResult<Bound<'_, PyList>> {
    let non_int = py.eval(c"lambda x: not x.is_integer", None, None)?;
    let int = py.eval(c"lambda x: x.is_integer", None, None)?;
    let (f, a) = c::tables::ABS;
    PyList::new(
        py,
        [
            PyTuple::new(py, [non_int, f.into_pyobject(py)?.into_any()])?,
            PyTuple::new(py, [int, a.into_pyobject(py)?.into_any()])?,
        ],
    )
}

/// The class attributes of a C printer class.
pub(crate) fn set_class_attrs(cls: &Bound<'_, PyType>, class: Class) -> PyResult<()> {
    let py = cls.py();
    cls.setattr("language", c::language(class))?;
    cls.setattr("printmethod", c::printmethod(class))?;
    cls.setattr("standard", c::standard(class))?;
    cls.setattr("_ns", c::namespace(class))?;
    cls.setattr("math_macros", py.None())?;
    cls.setattr(
        "reserved_words",
        PySet::new(py, c::tables::reserved_words(class))?,
    )?;
    let kf = PyDict::new(py);
    kf.set_item("Abs", abs_entry(py)?)?;
    for (k, v) in c::tables::functions(class) {
        kf.set_item(k, v)?;
    }
    cls.setattr("_kf", kf)?;
    super::type_tables::set_class_attrs(cls, class)
}
