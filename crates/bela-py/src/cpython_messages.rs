//! Built-in exceptions worded as the running interpreter words them (see
//! `bela_core::cpython`).

use pyo3::PyErr;
use pyo3::exceptions::{PyMemoryError, PyOverflowError, PyValueError, PyZeroDivisionError};
use bela_core::cpython;

pub(crate) fn zero_division(message: &str) -> PyErr {
    PyZeroDivisionError::new_err(cpython::zero_division_message(message))
}

pub(crate) fn value_error(message: impl AsRef<str>) -> PyErr {
    PyValueError::new_err(cpython::value_message(message.as_ref()))
}

/// A left shift too large for 3.14's integers: 3.12/3.13 attempt the
/// allocation instead (`bela_core::Error::ShiftOverflow`).
pub(crate) fn shift_overflow() -> PyErr {
    if cpython::minor() >= 14 {
        PyOverflowError::new_err("too many digits in integer")
    } else {
        PyMemoryError::new_err(())
    }
}
