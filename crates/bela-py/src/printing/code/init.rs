//! The code printer classes' attributes and `__init__`, and the Rust
//! printer's settings read back from a printer instance.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet, PyType};
use bela_code_printing::code::Class;
use bela_code_printing::code::CodeSettings;
use bela_code_printing::code::classes::Family;
use bela_code_printing::code::python;

/// The `_default_settings` of the printers of `class`.
fn default_settings<'py>(py: Python<'py>, class: Class) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("order", py.None())?;
    d.set_item("full_prec", "auto")?;
    d.set_item("error_on_reserved", false)?;
    d.set_item("reserved_word_suffix", "_")?;
    d.set_item("human", true)?;
    d.set_item("inline", false)?;
    d.set_item("allow_unknown_functions", false)?;
    d.set_item("strict", py.None())?;
    if python::is_python(class) {
        d.set_item("user_functions", PyDict::new(py))?;
        d.set_item("precision", 17)?;
        d.set_item("inline", true)?;
        d.set_item("fully_qualified_modules", true)?;
        d.set_item("contract", false)?;
        d.set_item("standard", "python3")?;
        if class == Class::SymPy {
            d.set_item("strict", false)?;
        }
        super::tensor_init::default_settings(&d, class)?;
    }
    super::simple_init::default_settings(&d, class)?;
    if class == Class::PyPrinter {
        super::python_printer::default_settings(&d)?;
    }
    if class.family() == Family::Fortran {
        super::fortran_init::default_settings(&d)?;
    }
    if class.family() == Family::C {
        super::c_init::default_settings(&d)?;
    }
    Ok(d)
}

/// A `(name, value)` table as a dict.
fn table<'py>(py: Python<'py>, t: Vec<(String, String)>) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (k, v) in t {
        d.set_item(k, v)?;
    }
    Ok(d)
}

/// Sets the class attributes of a code printer class of `class`: its
/// settings, tables, `language` and `printmethod`.
pub(crate) fn set_class_attrs(cls: &Bound<'_, PyType>, class: Class) -> PyResult<()> {
    let py = cls.py();
    cls.setattr("_default_settings", default_settings(py, class)?)?;
    super::simple_init::set_class_attrs(cls, class)?;
    if class.family() == Family::Fortran {
        super::fortran_init::set_class_attrs(cls)?;
    }
    if class.family() == Family::C {
        super::c_init::set_class_attrs(cls, class)?;
    }
    if !python::is_python(class) {
        cls.setattr("_operators", operators(py, class)?)?;
        return Ok(());
    }
    cls.setattr("language", python::language(class))?;
    cls.setattr("printmethod", python::printmethod(class))?;
    let kw = PySet::new(py, python::tables::RESERVED)?;
    cls.setattr("reserved_words", kw)?;
    let own = python::tables::own_functions;
    let kf = match class {
        Class::SciPy => {
            let mut t = own(Class::NumPy);
            t.extend(own(Class::SciPy));
            t
        }
        Class::NumPy | Class::CuPy | Class::Jax | Class::Mpmath | Class::Cmath => own(class),
        Class::Interval => own(Class::Mpmath),
        _ => python::tables::instance_functions(Class::Python),
    };
    cls.setattr("_kf", table(py, kf)?)?;
    let kc = python::tables::instance_constants(class);
    cls.setattr("_kc", table(py, kc)?)?;
    cls.setattr("_operators", operators(py, class)?)?;
    if matches!(
        class,
        Class::NumPy | Class::SciPy | Class::CuPy | Class::Jax
    ) {
        let module = bela_code_printing::code::python::numpy_module(class);
        cls.setattr("_module", module)?;
    }
    super::tensor_init::set_class_attrs(cls, class)
}

fn operators<'py>(py: Python<'py>, class: Class) -> PyResult<Bound<'py, PyDict>> {
    let ops = bela_code_printing::code::python::operators(class);
    let d = PyDict::new(py);
    d.set_item("and", ops.and)?;
    d.set_item("or", ops.or)?;
    d.set_item("not", ops.not)?;
    if let Some(x) = ops.xor {
        d.set_item("xor", x)?;
    }
    if let Some(x) = ops.equivalent {
        d.set_item("equivalent", x)?;
    }
    Ok(d)
}

/// `CodePrinter.__init__(settings)` and the subclasses' own.
pub(crate) fn init(
    printer: &Bound<'_, PyAny>,
    class: Class,
    settings: Option<&Bound<'_, PyAny>>,
) -> PyResult<()> {
    let py = printer.py();
    if class == Class::PyPrinter {
        return super::python_printer::init(printer, settings);
    }
    let value = crate::native::convert::retained_value(printer);
    let given = settings
        .map(crate::native::convert::retained_value)
        .unwrap_or(bela_native::Value::None);
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_init::prepare(c, &value, class, &given)
    })?;
    crate::printing::printer::_printer_init(printer, settings)?;
    let seeds = if super::simple_init::handles(class) {
        Some(super::simple_init::seeds(py, class)?)
    } else {
        None
    };
    let tensor_settings = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_init::finish(c, &value, class, &given, seeds)
    })?;
    if let Some(settings) = tensor_settings {
        super::tensor_init::finish_init(printer, class, &settings)?;
    }
    Ok(())
}

/// Runtime conversion is shared by both adapters; this boundary only
/// retains the Python printer and maps the shared error back to Python.
pub(crate) fn code_settings(printer: &Bound<'_, PyAny>, class: Class) -> PyResult<CodeSettings> {
    let value = crate::native::convert::retained_value(printer);
    crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_settings::code_settings(c, &value, class)
    })
}
