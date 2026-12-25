//! GC transport for immutable wrappers retaining a shared native owner.
//!
//! Several wrappers may retain the same owner. They share one tracked anchor,
//! so each wrapper reports its actual Python reference to that anchor, and the
//! anchor reports the owner's one runtime-view reference exactly once. There
//! is no copied namespace or mathematical state here. The registry is weak.
use bela_native::{Value, shared::SharedObject};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use std::sync::Mutex;

static ROOTS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

#[pyclass(
    frozen,
    weakref,
    name = "_SharedOwnerRoot",
    module = "sympy_bela._sympy_bela"
)]
pub(crate) struct SharedOwnerRoot {
    value: Mutex<Option<Value>>,
}
impl SharedOwnerRoot {
    pub(crate) fn value(&self) -> Option<Value> {
        self.value.lock().unwrap().clone()
    }
}
#[pymethods]
impl SharedOwnerRoot {
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        let Ok(value) = self.value.try_lock() else {
            return Ok(());
        };
        if let Some(value) = &*value {
            super::convert::visit_value(value, visit)?;
        }
        Ok(())
    }
    fn __clear__(&self) {
        let released = match self.value.try_lock() {
            Ok(mut value) => value.take(),
            Err(_) => return,
        };
        // Release runtime objects only after releasing the metadata lock.
        drop(released);
    }
}

pub(crate) fn shared(py: Python<'_>, owner: SharedObject) -> PyResult<Py<SharedOwnerRoot>> {
    let roots = ROOTS
        .get_or_try_init(py, || {
            py.import("weakref")?
                .getattr("WeakValueDictionary")?
                .call0()
                .map(Bound::unbind)
        })?
        .bind(py);
    let identity = owner.identity();
    let cached = roots.call_method1("get", (identity,))?;
    if !cached.is_none() {
        return Ok(cached.cast_into::<SharedOwnerRoot>()?.unbind());
    }
    let root = Bound::new(
        py,
        SharedOwnerRoot {
            value: Mutex::new(Some(Value::Shared(owner))),
        },
    )?;
    roots.set_item(identity, &root)?;
    Ok(root.unbind())
}
