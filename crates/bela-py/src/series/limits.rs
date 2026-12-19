//! Limit's public constructor codec; direction/sympification policy is shared.
use crate::core::Arg;
use pyo3::prelude::*;
use pyo3::types::{PyTuple, PyType};

/// `Limit(e, z, z0, dir="+")`, unevaluated.
#[pyfunction]
#[pyo3(
    signature = (_cls, e, z, z0, dir=Arg::Omitted),
    text_signature = "(_cls, e, z, z0, dir='+')"
)]
fn limit_new(
    py: Python<'_>,
    _cls: &Bound<'_, PyType>,
    e: &Bound<'_, PyAny>,
    z: &Bound<'_, PyAny>,
    z0: &Bound<'_, PyAny>,
    dir: Arg<'_>,
) -> PyResult<Py<PyAny>> {
    let mut args = vec![_cls.as_any().clone(), e.clone(), z.clone(), z0.clone()];
    if let Arg::Given(dir) = dir {
        args.push(dir.clone());
    }
    crate::native::call(py, "limit_new", &PyTuple::new(py, args)?, None)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(limit_new, m)?)?;
    crate::native::add_functions(m, &["limit", "gruntz"])
}
