//! The C and Fortran printers' type tables (`type_aliases`,
//! `type_mappings`, ...): the class attributes, the instance's tables
//! (the class's updated with the settings `__init__` pops), and the tables
//! the Rust printer reads.

use crate::Out;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet, PyTuple, PyType};
use bela_code_printing::code::Class;
use bela_code_printing::code::settings::TypeTables;

use bela_code_printing::code::slim_pr1::type_table_names as names;

fn strs<'py>(py: Python<'py>, v: &[String]) -> PyResult<Bound<'py, PySet>> {
    PySet::new(py, v)
}

/// The class's tables as Python dicts.
fn class_dicts<'py>(
    py: Python<'py>,
    t: &TypeTables,
) -> PyResult<Vec<(&'static str, Bound<'py, PyDict>)>> {
    let dict_of =
        |f: &dyn Fn(&Bound<'py, PyDict>) -> PyResult<()>| -> PyResult<Bound<'py, PyDict>> {
            let d = PyDict::new(py);
            f(&d)?;
            Ok(d)
        };
    Ok(vec![
        (
            "type_aliases",
            dict_of(&|d| {
                for (k, v) in &t.aliases {
                    d.set_item(Out(k.clone()), Out(v.clone()))?;
                }
                Ok(())
            })?,
        ),
        (
            "type_mappings",
            dict_of(&|d| {
                for (k, v) in &t.mappings {
                    d.set_item(Out(k.clone()), v)?;
                }
                Ok(())
            })?,
        ),
        (
            "type_headers",
            dict_of(&|d| {
                for (k, v) in &t.headers {
                    d.set_item(Out(k.clone()), strs(py, v)?)?;
                }
                Ok(())
            })?,
        ),
        (
            "type_macros",
            dict_of(&|d| {
                for (k, v) in &t.macros {
                    d.set_item(Out(k.clone()), PyTuple::new(py, v)?)?;
                }
                Ok(())
            })?,
        ),
        (
            "type_func_suffixes",
            dict_of(&|d| {
                for (k, v) in &t.func_suffixes {
                    d.set_item(Out(k.clone()), v)?;
                }
                Ok(())
            })?,
        ),
        (
            "type_literal_suffixes",
            dict_of(&|d| {
                for (k, v) in &t.literal_suffixes {
                    d.set_item(Out(k.clone()), v)?;
                }
                Ok(())
            })?,
        ),
        (
            "type_math_macro_suffixes",
            dict_of(&|d| {
                for (k, v) in &t.math_macro_suffixes {
                    d.set_item(Out(k.clone()), v)?;
                }
                Ok(())
            })?,
        ),
        (
            "type_modules",
            dict_of(&|d| {
                for (k, v) in &t.modules {
                    let m = PyDict::new(py);
                    for (a, b) in v {
                        m.set_item(a, b)?;
                    }
                    d.set_item(Out(k.clone()), m)?;
                }
                Ok(())
            })?,
        ),
    ])
}

/// Sets the class attributes of a C or Fortran printer class.
pub(crate) fn set_class_attrs(cls: &Bound<'_, PyType>, class: Class) -> PyResult<()> {
    let py = cls.py();
    // The types are the classes of `sympy.codegen.ast`.
    py.import("sympy_bela.codegen.ast")?;
    let Some(t) = bela_code_printing::code::codegen::types::tables(class) else {
        return Ok(());
    };
    let names = names(class);
    for (name, d) in class_dicts(py, &t)? {
        if names.contains(&name) || (class == Class::Fortran && name == "type_modules") {
            cls.setattr(name, d)?;
        }
    }
    Ok(())
}
