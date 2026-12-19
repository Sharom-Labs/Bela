//! The `doit` methods of special function classes (`beta.doit`), in
//! `sympy_bela._sympy_bela.functions.special`.
//!
//! `python/sympy_bela/functions/special/*.py` binds them.
#[allow(unused_imports)]
use bela_special::prelude::*;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::{Out, require};

/// `beta(*args).doit(**hints)`: the arguments done first unless
/// `deep=False`.
#[pyfunction]
#[pyo3(signature = (e, **hints))]
fn beta_doit(e: &Bound<'_, PyAny>, hints: Option<&Bound<'_, PyDict>>) -> PyResult<Out> {
    let py = e.py();
    let r = crate::native::call(
        py,
        "slim_ca1_beta_doit",
        &pyo3::types::PyTuple::new(py, [e])?,
        hints,
    )?;
    require(r.bind(py)).map(Out)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(beta_doit, m)?)?;
    Ok(())
}
