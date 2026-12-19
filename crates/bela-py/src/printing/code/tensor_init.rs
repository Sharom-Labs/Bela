//! The settings, class attributes and `__init__` of `TensorflowPrinter`
//! and `TorchPrinter`.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyType};
use bela_code_printing::code::Class;

/// The class's additions to `AbstractPythonCodePrinter._default_settings`.
pub(super) fn default_settings(d: &Bound<'_, PyDict>, class: Class) -> PyResult<()> {
    let py = d.py();
    match class {
        Class::Tensorflow => d.set_item("tensorflow_version", py.None()),
        Class::Torch => {
            d.set_item("torch_version", py.None())?;
            d.set_item("requires_grad", false)?;
            d.set_item("dtype", "torch.float64")
        }
        _ => Ok(()),
    }
}

/// The `ArrayPrinter` attributes (`_module`, `_einsum`, ...).
pub(super) fn set_class_attrs(cls: &Bound<'_, PyType>, class: Class) -> PyResult<()> {
    let attrs: &[(&str, &str)] = match class {
        Class::Tensorflow => &[
            ("_module", "tensorflow"),
            ("_einsum", "linalg.einsum"),
            ("_add", "math.add"),
            ("_transpose", "transpose"),
            ("_ones", "ones"),
            ("_zeros", "zeros"),
        ],
        Class::Torch => &[
            ("_module", "torch"),
            ("_einsum", "einsum"),
            ("_add", "add"),
            ("_transpose", "t"),
            ("_ones", "ones"),
            ("_zeros", "zeros"),
        ],
        _ => return Ok(()),
    };
    for (k, v) in attrs {
        cls.setattr(*k, *v)?;
    }
    Ok(())
}

static TENSORFLOW: PyOnceLock<Option<Py<PyAny>>> = PyOnceLock::new();
static TORCH: PyOnceLock<Option<Py<PyAny>>> = PyOnceLock::new();

/// `import_module(name).__version__`, None when the library isn't
/// installed (imported once, as SymPy does at the module's import).
fn library_version<'py>(py: Python<'py>, class: Class) -> Option<Bound<'py, PyAny>> {
    let (cell, name) = match class {
        Class::Tensorflow => (&TENSORFLOW, "tensorflow"),
        _ => (&TORCH, "torch"),
    };
    let lib = cell.get_or_init(py, || py.import(name).ok().map(|m| m.into_any().unbind()));
    lib.as_ref()?.bind(py).getattr("__version__").ok()
}

/// `__init__`: `tensorflow_version` or `torch_version` (the installed
/// library's when not given), and Torch's `requires_grad` and `dtype`.
pub(super) fn finish_init(
    printer: &Bound<'_, PyAny>,
    class: Class,
    settings: &bela_native::Value,
) -> PyResult<()> {
    let py = printer.py();
    let receiver = crate::native::convert::retained_value(printer);
    let version = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_pr1_init::tensor_fields(c, &receiver, class, settings)
    })?;
    let Some((key, version)) = version else {
        return Ok(());
    };
    let mut version = crate::native::value_to_py(py, version, None)?;
    if version.is_none()
        && let Some(v) = library_version(py, class)
    {
        version = v;
    }
    printer.setattr(key, version)
}
