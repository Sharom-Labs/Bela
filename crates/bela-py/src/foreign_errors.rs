//! Transport callbacks' original exceptions through owned engine errors.
use std::any::Any;
use std::fmt;

use pyo3::exceptions::{
    PyException, PyMemoryError, PyRecursionError, PyTypeError, PyValueError, PyZeroDivisionError,
};
use pyo3::prelude::*;
use bela_core::foreign::{ExceptionKind, ForeignError, ForeignException};

pub(crate) struct PythonException {
    error: PyErr,
    kind: ExceptionKind,
    class_name: Option<String>,
}

impl PythonException {
    pub(crate) fn new(error: PyErr) -> Self {
        let kind = crate::host_attach(|py| {
            // Ctrl-C (and the other exceptions that are not `Exception`s),
            // or running out of stack or memory, stopped the computation:
            // whatever it returns must not be memoized.
            if !error.is_instance_of::<PyException>(py)
                || error.is_instance_of::<PyRecursionError>(py)
                || error.is_instance_of::<PyMemoryError>(py)
            {
                bela_core::interrupt::note_cut_short();
            }
            if error.is_instance_of::<PyValueError>(py) {
                ExceptionKind::Value
            } else if error.is_instance_of::<PyTypeError>(py) {
                ExceptionKind::Type
            } else if error.is_instance_of::<PyZeroDivisionError>(py) {
                ExceptionKind::ZeroDivision
            } else {
                ExceptionKind::Other
            }
        });
        let class_name =
            crate::host_attach(|py| error.get_type(py).name().ok().map(|name| name.to_string()));
        Self {
            error,
            kind,
            class_name,
        }
    }
}

impl ForeignException for PythonException {
    fn kind(&self) -> ExceptionKind {
        self.kind
    }

    fn class_name(&self) -> Option<&str> {
        self.class_name.as_deref()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn exception_class(&self) -> Option<&'static str> {
        // Keep subclass exceptions opaque: their base is not their class.
        // Merely publishing a builtin's name must not replace the original
        // exception object or its arguments when it returns to Python.
        crate::host_attach(|py| {
            let class = self.error.get_type(py);
            macro_rules! builtin_classes {
                ($($name:ident),* $(,)?) => {$(
                    if class.is(py.get_type::<pyo3::exceptions::$name>()) {
                        return Some(stringify!($name).strip_prefix("Py").expect("Py exception"));
                    }
                )*};
            }
            builtin_classes!(
                PyTypeError,
                PyValueError,
                PyIndexError,
                PyKeyError,
                PyOverflowError,
                PyZeroDivisionError,
                PyAttributeError,
                PyRuntimeError,
                PyRecursionError,
                PyNotImplementedError,
                PyImportError,
                PyStopIteration,
                PyMemoryError,
            );
            None
        })
    }
}

impl fmt::Debug for PythonException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PythonException(..)")
    }
}

impl fmt::Display for PythonException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        crate::host_attach(|py| match self.error.value(py).str() {
            Ok(message) => f.write_str(&message.to_string_lossy()),
            Err(_) => f.write_str("<exception str() failed>"),
        })
    }
}

pub(crate) fn restore(error: &ForeignError) -> PyErr {
    crate::host_attach(
        |py| match error.payload().downcast_ref::<PythonException>() {
            Some(exception) => exception.error.clone_ref(py),
            None => pyo3::exceptions::PyRuntimeError::new_err(error.to_string()),
        },
    )
}

/// An engine error carrying a Python exception, restored unchanged when
/// the error reaches Python again.
pub(crate) fn foreign(error: PyErr) -> bela_core::Error {
    bela_core::Error::Foreign(ForeignError::new(PythonException::new(error)))
}
