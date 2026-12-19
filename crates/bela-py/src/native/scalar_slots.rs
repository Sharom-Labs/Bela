//! Original scalar-slot identities captured at canonical class installation.
//! Mutable __module__/__name__ strings never prove native arithmetic safety.
use pyo3::{
    prelude::*,
    sync::PyOnceLock,
    types::{PyDict, PyTuple, PyType},
};
static ORIGINALS: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
const SLOTS: &[&str] = &[
    "__add__", "__radd__", "__sub__", "__rsub__", "__mul__", "__rmul__", "__neg__", "__lt__",
    "__gt__", "__le__", "__ge__", "__eq__", "__ne__",
];
fn originals(py: Python<'_>) -> &Bound<'_, PyDict> {
    ORIGINALS
        .get_or_init(py, || PyDict::new(py).unbind())
        .bind(py)
}
pub(super) fn capture(class: &Bound<'_, PyType>, name: &str) -> PyResult<()> {
    let py = class.py();
    // The class registry is first-owner-wins. A later subclass installation
    // must neither replace a canonical identity nor bless its caller slots.
    if !class.get_type().is(py.get_type::<PyType>())
        || super::classes::get(py, name)?.is_none_or(|owner| !owner.is(class))
    {
        return Ok(());
    }
    let key = class.as_ptr() as usize;
    if originals(py).contains(key)? {
        return Ok(());
    }
    let mro = class.getattr("__mro__")?.cast_into::<PyTuple>()?;
    let slots = PyDict::new(py);
    for name in SLOTS {
        if let Some(slot) = super::record_profile::lookup(&mro, name)? {
            slots.set_item(name, slot)?;
        }
    }
    originals(py).set_item(key, slots)
}
pub(super) fn is_default(
    value: &Bound<'_, PyAny>,
    canonical: &Bound<'_, PyAny>,
    slot: &str,
) -> PyResult<bool> {
    let py = value.py();
    let actual = value.get_type();
    let Ok(canonical) = canonical.cast::<PyType>() else {
        return Ok(false);
    };
    if !actual.get_type().is(py.get_type::<PyType>())
        || !canonical.get_type().is(py.get_type::<PyType>())
    {
        return Ok(false);
    }
    let mro = actual.getattr("__mro__")?.cast_into::<PyTuple>()?;
    let Some(member) = super::record_profile::lookup(&mro, slot)? else {
        return Ok(false);
    };
    let bases = canonical.getattr("__mro__")?.cast_into::<PyTuple>()?;
    for base in bases.iter() {
        if !mro.iter().any(|actual| actual.is(&base)) {
            continue;
        }
        if let Some(saved) = originals(py).get_item(base.as_ptr() as usize)? {
            let expected = saved.cast::<PyDict>()?.get_item(slot)?;
            return Ok(expected.is_some_and(|expected| member.is(&expected)));
        }
        // Builtin int/float classes are immutable; their original slots cannot
        // be replaced. This also proves inherited slots on caller subclasses.
        if base.is(py.get_type::<pyo3::types::PyInt>())
            || base.is(py.get_type::<pyo3::types::PyFloat>())
        {
            return Ok(super::record_profile::lookup(&bases, slot)?
                .is_some_and(|expected| member.is(&expected)));
        }
    }
    Ok(false)
}
