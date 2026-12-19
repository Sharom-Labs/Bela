//! Control view codecs; all domain policy lives in physics/native-physics.
mod matrix;
mod pid;
mod state_space;
use pyo3::prelude::*;
/// Representation-only forwarder for constructors that publish a weak view.
pub(super) fn native<'py>(
    py: Python<'py>,
    name: &str,
    args: &[&Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::convert::to_py(py, native_value(py, name, args)?, None)
}
pub(super) fn native_value<'py>(
    py: Python<'py>,
    name: &str,
    args: &[&Bound<'py, PyAny>],
) -> PyResult<bela_native::Value> {
    let op = bela_native::find(name).expect("PH1 operation");
    let values = args
        .iter()
        .map(|v| crate::native::convert::argument(op, v))
        .collect::<PyResult<Vec<_>>>()?;
    crate::native::with_ctx(py, |c| {
        op.run(
            c,
            &bela_native::bind(op, values, Vec::<(String, bela_native::Value)>::new())?,
        )
    })
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    state_space::register(m)?;
    pid::register(m)?;
    matrix::register(m)?;
    Ok(())
}
