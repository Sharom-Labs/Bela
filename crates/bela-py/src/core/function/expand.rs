//! `expand(e, **hints)` and `Expr.expand` are operations of the shared
//! native API (`bela_native::ops::expand`), installed here as builtins;
//! `_mexpand` stays a direct binding.

use pyo3::prelude::*;

use crate::Out;

/// `_mexpand(expr, recursive=False)`.
#[pyfunction]
#[pyo3(signature = (expr, recursive=false))]
fn _mexpand(expr: &Bound<'_, PyAny>, recursive: bool) -> PyResult<Option<Out>> {
    if expr.is_none() {
        return Ok(None);
    }
    let e = crate::core::sympify::sympify_expr(expr)?;
    bela_native::ops::slim_co2_function::mexpand(&e, recursive)
        .map(|r| Some(Out(r)))
        .map_err(crate::err)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["expand"])?;
    m.add_function(wrap_pyfunction!(_mexpand, m)?)?;
    Ok(())
}
