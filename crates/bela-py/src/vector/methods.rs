//! Preserve the original PyCFunction view of a directional derivative.
use super::PyR;
use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyDict, PyTuple};
use bela_core::Expr;
use bela_native::ops::slim_vc1_vector as kernel;

pub(super) fn directional<'py>(py: Python<'py>, direction: Expr) -> PyR<'py> {
    let callable = PyCFunction::new_closure(
        py,
        Some(c"directional_derivative"),
        None,
        move |args: &Bound<'_, PyTuple>, _: Option<&Bound<'_, PyDict>>| -> PyResult<Py<PyAny>> {
            let py = args.py();
            let args: Vec<_> = args
                .iter()
                .map(|value| crate::native::convert::retained_value(&value))
                .collect();
            let value =
                crate::native::with_ctx(py, |c| kernel::directional_value(c, &direction, &args))?;
            Ok(crate::native::value_to_py(py, value, None)?.unbind())
        },
    )?;
    Ok(callable.into_any())
}
