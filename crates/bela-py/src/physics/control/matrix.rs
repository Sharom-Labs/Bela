//! TransferFunctionMatrix view codec; validation and math are shared kernels.
use pyo3::prelude::*;
use pyo3::types::PyType;
use bela_native::Value;
#[pyfunction]
fn _control_tfm_new<'py>(
    cls: &Bound<'py, PyType>,
    arg: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let Value::Tuple(mut fields) =
        super::native_value(py, "_slim_ph1_control_tfm_new", &[cls.as_any(), arg])?
    else {
        unreachable!("TFM view codec")
    };
    let flag = crate::native::convert::to_py(py, fields.pop().expect("flag"), None)?;
    let matrix = crate::native::convert::to_py(py, fields.pop().expect("matrix"), None)?;
    let Value::Expr(node) = fields.pop().expect("node") else {
        unreachable!("TFM node codec")
    };
    let obj = crate::wrappers::new_instance_raw(py, cls, node)?;
    obj.setattr("_expr_mat", matrix)?;
    obj.setattr("is_StateSpace_object", flag)?;
    crate::wrappers::remember(&obj);
    crate::native::remember_owned_view(&obj)?;
    Ok(obj)
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_control_tfm_new, m)?)?;
    Ok(())
}
