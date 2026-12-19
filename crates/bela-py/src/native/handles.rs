//! Weak wrapper identity for engine-owned shared handles, independent of kind.
//! A live wrapper owns its engine Arc; the weak registry owns neither. This
//! permits C-only ownership and later re-wrapping without pinning Python data.
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

static WRAPPERS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

pub(super) fn wrap<'py>(
    py: Python<'py>,
    kind: u16,
    identity: usize,
    make: impl FnOnce() -> PyResult<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let registry = WRAPPERS
        .get_or_try_init(py, || {
            py.import("weakref")?
                .getattr("WeakValueDictionary")?
                .call0()
                .map(Bound::unbind)
        })?
        .bind(py);
    let key = (kind, identity);
    let cached = registry.call_method1("get", (key,))?;
    if !cached.is_none() {
        return Ok(cached);
    }
    let object = make()?;
    registry.set_item(key, &object)?;
    Ok(object)
}
