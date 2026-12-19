//! `Expr.extract_additively` and its helper `_corem` (`Expr.coeff` is the
//! shared operation `bela_native::ops::expr_coeff`).

use pyo3::prelude::*;

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "_corem",
        crate::native::function(m.as_any(), "_adapter.ar3._corem")?,
    )?;
    Ok(())
}
