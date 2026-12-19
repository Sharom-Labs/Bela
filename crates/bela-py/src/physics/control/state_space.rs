//! StateSpace view publication; native records own the constructor policy.
use pyo3::prelude::*;
use pyo3::types::PyType;
#[pyfunction]
fn _control_ss_new<'py>(
    cls: &Bound<'py, PyType>,
    a: &Bound<'py, PyAny>,
    b: &Bound<'py, PyAny>,
    c: &Bound<'py, PyAny>,
    d: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let obj = super::native(
        cls.py(),
        "_slim_ph1_control_ss_new",
        &[cls.as_any(), a, b, c, d],
    )?;
    crate::wrappers::remember(&obj);
    Ok(obj)
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_control_ss_new, m)?)?;
    Ok(())
}
