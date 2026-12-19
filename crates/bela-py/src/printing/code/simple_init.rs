//! The class attributes and `__init__` of the printers whose setup is
//! plain data (Octave, Julia, ...): their `_default_settings`,
//! `language`, `printmethod` and `known_functions`.

use std::collections::HashMap;
use std::sync::Mutex;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFrozenSet, PySet, PyType};
use bela_code_printing::code;
use bela_code_printing::code::Class;
use bela_code_printing::code::Known;
use bela_code_printing::code::SettingValue;

/// Whether the class's setup is plain data.
pub(crate) fn handles(class: Class) -> bool {
    code::language_and_printmethod(class).is_some()
}

/// The class's additions to `CodePrinter._default_settings`.
pub(crate) fn default_settings(d: &Bound<'_, PyDict>, class: Class) -> PyResult<()> {
    let py = d.py();
    for (k, v) in code::default_settings(class) {
        match v {
            SettingValue::None => d.set_item(k, py.None())?,
            SettingValue::Bool(b) => d.set_item(k, b)?,
            SettingValue::Int(i) => d.set_item(k, i)?,
            SettingValue::Str(s) => d.set_item(k, s)?,
            SettingValue::EmptyDict => d.set_item(k, PyDict::new(py))?,
            SettingValue::EmptySet => d.set_item(k, PySet::empty(py)?)?,
        }
    }
    Ok(())
}

pub(crate) fn set_class_attrs(cls: &Bound<'_, PyType>, class: Class) -> PyResult<()> {
    if let Some((language, printmethod)) = code::language_and_printmethod(class) {
        cls.setattr("language", language)?;
        cls.setattr("printmethod", printmethod)?;
    }
    if class == Class::Rust {
        super::rust_init::set_class_attrs(cls)?;
    }
    Ok(())
}

/// The Python function object is runtime class data (its identity is visible
/// in known_functions); selection/wrapping policy belongs to the kernel.
fn always(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static ALWAYS: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    Ok(ALWAYS
        .get_or_try_init(py, || {
            py.eval(c"lambda *x: True", None, None).map(Bound::unbind)
        })?
        .bind(py)
        .clone())
}
fn entry<'py>(
    py: Python<'py>,
    class: Class,
    value: Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let condition = if class == Class::Mathematica {
        crate::native::convert::retained_value(&always(py)?)
    } else {
        bela_native::Value::None
    };
    let value = crate::native::convert::retained_value(&value);
    let value = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_init::entry(c, class, value, &condition)
    })?;
    crate::native::value_to_py(py, value, None)
}

pub(super) fn seeds(
    py: Python<'_>,
    class: Class,
) -> PyResult<bela_native::ops::slim_pr1_init::Seeds> {
    let (words, functions) = class_tables(py, class)?;
    Ok(bela_native::ops::slim_pr1_init::Seeds {
        words: words.map(|value| crate::native::convert::retained_value(value.bind(py).as_any())),
        functions: crate::native::convert::retained_value(functions.bind(py).as_any()),
        always: if class == Class::Mathematica {
            crate::native::convert::retained_value(&always(py)?)
        } else {
            bela_native::Value::None
        },
    })
}

type ClassTables = (Option<Py<PyFrozenSet>>, Py<PyDict>);

/// The class's default `reserved_words` (None when there are none) and
/// `known_functions`, built once: each instance's `__init__` copies them.
fn class_tables(py: Python<'_>, class: Class) -> PyResult<ClassTables> {
    static TABLES: Mutex<Option<HashMap<Class, ClassTables>>> = Mutex::new(None);
    let share = |t: &ClassTables| (t.0.as_ref().map(|w| w.clone_ref(py)), t.1.clone_ref(py));
    if let Some(t) = TABLES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(&class))
    {
        return Ok(share(t));
    }
    let defaults = code::defaults(class);
    let words = if defaults.reserved_words.is_empty() {
        None
    } else {
        Some(PyFrozenSet::new(py, defaults.reserved_words.iter())?.unbind())
    };
    let kf = PyDict::new(py);
    for (k, v) in defaults.known_functions.iter() {
        if let Known::Name(n) = v {
            kf.set_item(k, entry(py, class, n.into_pyobject(py)?.into_any())?)?;
        }
    }
    let t = (words, kf.unbind());
    let out = share(&t);
    TABLES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(class, t);
    Ok(out)
}
