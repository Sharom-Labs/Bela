//! `sympy.polys.agca` and the old rings of `sympy.polys.domains`
//! (`old_polynomialring`, `old_fractionfield`, `quotientring`) over
//! `bela_polys::agca`.

pub(crate) mod elements;
pub(crate) mod homs;
pub(crate) mod ideals;
pub(crate) mod module_order;
pub(crate) mod modules;
pub(crate) mod rings;
pub(crate) mod vectors;

use pyo3::prelude::*;

// Keep the original descriptors alive: pointer identity detects replacement,
// including replacement by another native descriptor, without caching a result
// across class mutations. Capture before exposing the classes to user code.
static FIELDS: pyo3::sync::PyOnceLock<Vec<(&'static str, Py<PyAny>)>> =
    pyo3::sync::PyOnceLock::new();

/// Inspect type dictionaries, never invoke a user descriptor as a guard.
fn member_matches(
    class: &Bound<'_, pyo3::types::PyType>,
    name: &Bound<'_, pyo3::types::PyString>,
    expected: &Py<PyAny>,
    stored: bool,
) -> bool {
    let py = class.py();
    let Ok(mro) = class.getattr(pyo3::intern!(py, "__mro__")) else {
        return false;
    };
    let Ok(mro) = mro.cast::<pyo3::types::PyTuple>() else {
        return false;
    };
    for base in mro.iter() {
        // The type's own dictionary, never a descriptor result. Not
        // `PyObject_GenericGetDict`: on a static builtin type (the MRO always
        // ends at `object`) that writes a fresh dict into the type.
        let Some(dict) = crate::native::type_watch::dictionary(&base) else {
            return false;
        };
        let Ok(dict) = dict.cast::<pyo3::types::PyDict>() else {
            return false;
        };
        let Ok(member) = dict.get_item(name) else {
            return false;
        };
        // Source constructors store these fields in __dict__: non-data
        // descriptors cannot shadow an instance field.
        let found = member.map(|member| {
            member.as_ptr() == expected.as_ptr()
                || (stored
                    // SAFETY: a live object's type, read with the GIL held.
                    && unsafe {
                        pyo3::ffi::PyType_GetSlot(
                            pyo3::ffi::Py_TYPE(member.as_ptr()),
                            pyo3::ffi::Py_tp_descr_set,
                        )
                    }
                    .is_null())
        });
        if let Some(same) = found {
            return same;
        }
    }
    stored
}

pub(crate) fn default_member(
    py: Python<'_>,
    class: &Bound<'_, pyo3::types::PyType>,
    name: &str,
    key: &str,
) -> bool {
    FIELDS.get(py).is_some_and(|members| {
        members
            .iter()
            .filter(|(k, _)| *k == key)
            .any(|(_, original)| {
                let name = match name {
                    "_module" => pyo3::intern!(py, "_module").clone(),
                    "is_zero" => pyo3::intern!(py, "is_zero").clone(),
                    _ => pyo3::types::PyString::new(py, name),
                };
                member_matches(
                    class,
                    &name,
                    original,
                    matches!(key, "ideal_module" | "ideal_ring" | "module_gens"),
                )
            })
    })
}

/// Project stored source fields through their retained native getsets.
/// This preserves instance-field precedence when a class gains a non-data
/// descriptor, without executing that descriptor during protocol lookup.
pub(crate) fn stored_field<'py>(
    object: &Bound<'py, PyAny>,
    name: &str,
) -> Option<PyResult<Bound<'py, PyAny>>> {
    if !matches!(name, "_module" | "ring" | "gens") {
        return None;
    }
    let py = object.py();
    if object.cast::<modules::PyModuleBase>().is_err() || name != "gens" {
        return None;
    }
    let (key, ideal) = ("module_gens", false);
    let class = object.get_type();
    if !default_getattro(&class, ideal) || !default_member(py, &class, name, key) {
        return None;
    }
    let (_, descriptor) = FIELDS.get(py)?.iter().find(|(k, _)| *k == key)?;
    Some(
        descriptor
            .bind(py)
            .call_method1(pyo3::intern!(py, "__get__"), (object, class)),
    )
}

/// Retired ideal views no longer carry a borrowed native fast frame.
pub(crate) fn zero_module<'a>(
    _: &'a Bound<'_, PyAny>,
) -> Option<&'a std::sync::Arc<bela_polys::agca::Module>> {
    None
}

pub(crate) fn default_getattro(class: &Bound<'_, pyo3::types::PyType>, ideal: bool) -> bool {
    if ideal {
        return false;
    }
    let module = class.py().get_type::<modules::PyModuleBase>();
    // SAFETY: live Python type objects and a stable ABI slot.
    unsafe {
        pyo3::ffi::PyType_GetSlot(class.as_type_ptr(), pyo3::ffi::Py_tp_getattro)
            == pyo3::ffi::PyType_GetSlot(module.as_type_ptr(), pyo3::ffi::Py_tp_getattro)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<elements::QuotientRingElement>()?;
    rings::register(m)?;
    modules::register(m)?;
    let py = m.py();
    crate::native::_native_install(&py.get_type::<modules::PyModuleBase>(), "Module")?;
    crate::native::_native_install(&py.get_type::<modules::PyFreeModule>(), "FreeModule")?;
    crate::native::_native_install(&py.get_type::<modules::PySubModule>(), "SubModule")?;
    crate::native::_native_install(
        &py.get_type::<modules::PyQuotientModule>(),
        "QuotientModule",
    )?;
    crate::native::_native_install(
        &py.get_type::<modules::PyFreeModulePolyRing>(),
        "FreeModulePolyRing",
    )?;
    crate::native::_native_install(
        &py.get_type::<modules::PyFreeModuleQuotientRing>(),
        "FreeModuleQuotientRing",
    )?;
    crate::native::_native_install(
        &py.get_type::<modules::PySubQuotientModule>(),
        "SubQuotientModule",
    )?;
    crate::native::_native_install(
        &py.get_type::<modules::PySubModulePolyRing>(),
        "SubModulePolyRing",
    )?;
    homs::register(m)?;
    let py = m.py();
    FIELDS.get_or_try_init(py, || -> PyResult<_> {
        let module = py.get_type::<modules::PyModuleBase>();
        Ok(vec![
            ("module_gens", module.getattr("gens")?.unbind()),
            (
                "module_full",
                py.get_type::<modules::PySubModule>()
                    .getattr("is_full_module")?
                    .unbind(),
            ),
            ("module_zero", module.getattr("is_zero")?.unbind()),
            (
                "module_zero",
                py.get_type::<modules::PyFreeModule>()
                    .getattr("is_zero")?
                    .unbind(),
            ),
            (
                "module_zero",
                py.get_type::<modules::PySubModule>()
                    .getattr("is_zero")?
                    .unbind(),
            ),
            (
                "module_zero",
                py.get_type::<modules::PyQuotientModule>()
                    .getattr("is_zero")?
                    .unbind(),
            ),
        ])
    })?;
    Ok(())
}
