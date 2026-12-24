//! The limit on the nesting of the containers that are converted.

use pyo3::prelude::*;
use std::cell::Cell;

/// Deeper lists, tuples, and dicts raise `RecursionError`, as a list that
/// contains itself does.
const DEEPEST: usize = 1000;

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// One level of a conversion that calls itself for the items of a container,
/// as long as this lives.
pub(crate) struct Level(());

impl Level {
    pub(crate) fn enter(py: Python<'_>) -> PyResult<Level> {
        if DEPTH.get() >= DEEPEST {
            return Err(pyo3::exceptions::PyRecursionError::new_err(
                "maximum recursion depth exceeded while converting a container",
            ));
        }
        // Python knows how much of the stack is left.
        if unsafe { pyo3::ffi::Py_EnterRecursiveCall(c" while converting a container".as_ptr()) }
            != 0
        {
            return Err(PyErr::fetch(py));
        }
        DEPTH.set(DEPTH.get() + 1);
        Ok(Level(()))
    }
}

impl Drop for Level {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);
        unsafe { pyo3::ffi::Py_LeaveRecursiveCall() };
    }
}
