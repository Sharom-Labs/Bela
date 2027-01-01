//! Translate an engine unwind at the Python dispatch boundary, after Rust
//! has dropped the operation's guards, into an ordinary Python exception.

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;

/// The boundary discards the interrupted result. It neither holds a lock
/// across the operation nor tries to resume an interrupted computation.
pub(crate) fn dispatch<T>(f: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    let f = || bela_core::interrupt::watched(f);
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(result)) => result,
        // The user stopped it (Ctrl-C), whatever `f` made of that.
        Ok(Err(stopped)) => {
            crate::clear_callback_error();
            Err(Python::attach(|py| {
                crate::native::error(py, stopped.into())
            }))
        }
        Err(payload) => {
            // Also clear after unwinding: Drop can release a slot the hook
            // could not clear while the panicking frame still borrowed it.
            recover();
            let message = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("non-text panic payload");
            Err(PyRuntimeError::new_err(format!(
                "Bela internal error (Rust panic): {message}"
            )))
        }
    }
}

/// The same boundary for a raw codec. None still means "try the binder";
/// a NULL return now means the operation raised and must not be retried.
pub(crate) fn raw(
    py: Python<'_>,
    f: impl FnOnce() -> Option<PyResult<Py<PyAny>>>,
) -> Option<*mut pyo3::ffi::PyObject> {
    match dispatch(|| f().transpose()) {
        Ok(result) => result.map(Py::into_ptr),
        Err(error) => {
            error.restore(py);
            Some(std::ptr::null_mut())
        }
    }
}

fn recover() {
    bela_core::unwind::recover_after_panic();
    crate::clear_callback_error();
}

/// Panic with a pending error and live recursion guards, through dispatch.
#[pyfunction]
pub(crate) fn _panic_for_testing() -> PyResult<()> {
    dispatch(|| {
        bela_core::unwind::panic_for_testing();
        Ok(())
    })
}

/// Install the hook (once per process), chained before the previous one.
pub(crate) fn install_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let expected = bela_core::interrupt::cut_short();
            recover();
            if !expected {
                previous(info);
            }
        }));
    });
}
