//! Preserve the original PyCFunction view of an inverse transformation.
use super::PyR;
use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyDict, PyTuple};
use bela_core::Expr;
use bela_native::ops::slim_vc1_vector_systems as kernel;

pub(super) fn inverse_function<'py>(py: Python<'py>, system: Expr) -> PyR<'py> {
    let callable = PyCFunction::new_closure(
        py,
        Some(c"transformation_from_parent"),
        None,
        move |args: &Bound<'_, PyTuple>, _: Option<&Bound<'_, PyDict>>| -> PyResult<Py<PyAny>> {
            let py = args.py();
            let args: Vec<_> = args
                .iter()
                .map(|value| crate::native::convert::retained_value(&value))
                .collect();
            let value = crate::native::with_ctx(py, |c| kernel::inverse_value(c, &system, &args))?;
            Ok(super::view(py, bela_native::ops::slim_vc1_vector::Output::Value(value))?.unbind())
        },
    )?;
    Ok(callable.into_any())
}
