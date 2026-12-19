//! Snapshot the interpreter's current decimal conversion limit per print call.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use bela_core::display::digits::DecimalDigitsGuard;

fn limit(py: Python<'_>) -> PyResult<usize> {
    static GET: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let get = GET.get_or_try_init(py, || {
        Ok::<_, PyErr>(
            py.import("sys")?
                .getattr("get_int_max_str_digits")?
                .unbind(),
        )
    })?;
    get.bind(py).call0()?.extract()
}

pub(crate) fn scope(py: Python<'_>) -> PyResult<DecimalDigitsGuard> {
    Ok(DecimalDigitsGuard::new(limit(py)?))
}

pub(crate) fn install(py: Python<'_>) -> PyResult<()> {
    limit(py)?;
    bela_core::display::digits::install_host_limit(|| {
        Python::try_attach(|py| {
            limit(py).unwrap_or_else(|error| {
                crate::stash(error);
                0
            })
        })
        .unwrap_or(0)
    });
    Ok(())
}
