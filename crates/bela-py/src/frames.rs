//! Python stack frames, as native functions see them.

use pyo3::prelude::*;

/// The innermost running Python frame, `sys._getframe(0)`: a native
/// function's caller. `None` when no Python code is running, as in a call
/// from a program that embeds Python.
pub(crate) fn running_frame(py: Python<'_>) -> Option<Bound<'_, PyAny>> {
    // SAFETY: attached; the frame is borrowed from the thread state.
    unsafe { Bound::from_borrowed_ptr_or_opt(py, pyo3::ffi::PyEval_GetFrame().cast()) }
}
