//! Classical Point views: class metadata and shared-operation transport.
mod velocity;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

fn call<'py>(
    name: &str,
    this: &Bound<'py, PyAny>,
    rest: &[&Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    let args = std::iter::once(this.clone())
        .chain(rest.iter().map(|value| (*value).clone()))
        .collect::<Vec<_>>();
    Ok(
        crate::native::call(this.py(), name, &PyTuple::new(this.py(), args)?, None)?
            .into_bound(this.py()),
    )
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    velocity::register(m)
}
