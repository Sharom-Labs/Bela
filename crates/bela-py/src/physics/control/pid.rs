//! PID view publication; constructor policy and state live in the engine.
use pyo3::prelude::*;
use pyo3::types::PyType;
#[pyfunction]
fn _control_pid_new<'py>(
    cls: &Bound<'py, PyType>,
    kp: &Bound<'py, PyAny>,
    ki: &Bound<'py, PyAny>,
    kd: &Bound<'py, PyAny>,
    tf: &Bound<'py, PyAny>,
    var: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let obj = super::native(
        cls.py(),
        "_slim_ph1_control_pid_new",
        &[cls.as_any(), kp, ki, kd, tf, var],
    )?;
    crate::wrappers::remember(&obj);
    Ok(obj)
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_control_pid_new, m)?)?;
    Ok(())
}
