//! Weak projections of lexical functions. This registry never owns a callable.
//! Explicit source-cache owners can retain their projection in native owner
//! state; ordinary lexical functions remain weak and cycle-collectable.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use pyo3::prelude::*;
use bela_native::shared::{SharedObject, WeakObject};

type View = (WeakObject, Py<PyAny>);
fn views() -> &'static Mutex<HashMap<usize, View>> {
    static VIEWS: OnceLock<Mutex<HashMap<usize, View>>> = OnceLock::new();
    VIEWS.get_or_init(Default::default)
}

pub(super) fn get<'py>(
    py: Python<'py>,
    native: &SharedObject,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if let Some(view) = bela_native::object::callable::retained_projection(
        &bela_native::Value::Shared(native.clone()),
    ) {
        return Ok(super::convert::foreign(py, &view));
    }
    // Do not run Python, including weakref calls, under the registry lock.
    let cached = views()
        .lock()
        .unwrap()
        .get(&native.identity())
        .map(|(_, view)| view.clone_ref(py));
    let Some(view) = cached else {
        return Ok(None);
    };
    // identity() is the Arc allocation address. The entry's WeakObject keeps
    // that allocation reserved, even after its state dies, so an unrelated
    // owner cannot reuse this key while the entry exists. Our native argument
    // keeps the matched owner alive after releasing the registry lock.
    // prepare() creates an exact private weak reference with no callback.
    // Read that reference directly instead of invoking its callable slot.
    let view = view.bind(py).cast::<pyo3::types::PyWeakrefReference>()?;
    Ok(view.upgrade())
}

pub(super) fn insert(
    py: Python<'_>,
    native: &SharedObject,
    function: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let weakref = prepare(py, function)?;
    publish(py, native, weakref);
    Ok(())
}

/// Prepare before any component locks: no replaceable module helper.
pub(super) fn prepare(py: Python<'_>, function: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            pyo3::ffi::PyWeakref_NewRef(function.as_ptr(), std::ptr::null_mut()),
        )
    }
    .map(Bound::unbind)
}

/// Infallible native bookkeeping, used only after whole-component commit.
pub(super) fn publish(py: Python<'_>, native: &SharedObject, weakref: Py<PyAny>) {
    // Reading our exact callback-free weak reference only increments a live
    // object's refcount. Explicit cache ownership is committed with the view.
    if bela_native::object::callable::owns_projection(&bela_native::Value::Shared(native.clone()))
        && let Ok(reference) = weakref.bind(py).cast::<pyo3::types::PyWeakrefReference>()
        && let Some(function) = reference.upgrade()
    {
        bela_native::object::callable::retain_projection(
            &bela_native::Value::Shared(native.clone()),
            super::raw(function),
        );
    }
    let retired = {
        let mut views = views().lock().unwrap();
        let mut retired = Vec::new();
        if views.len() % 64 == 0 {
            let dead = views
                .iter()
                .filter_map(|(key, (owner, _))| (!owner.is_alive()).then_some(*key))
                .collect::<Vec<_>>();
            for key in dead {
                retired.extend(views.remove(&key));
            }
        }
        retired.extend(views.insert(native.identity(), (native.downgrade(), weakref)));
        retired
    };
    drop(retired);
}
