//! Runtime class-repr callback only. DimensionSystem policy is shared native.
use pyo3::prelude::*;
use bela_core::Expr;

fn type_repr(e: &Expr) -> String {
    crate::host_attach(|py| {
        crate::wrappers::class_of(py, e)
            .repr()
            .map(|s| s.to_string())
            .unwrap_or_else(|_| "<class 'sympy.core.expr.Expr'>".into())
    })
}

pub(super) fn register(_: &Bound<'_, PyModule>) -> PyResult<()> {
    bela_physics::units::set_type_repr(type_repr);
    Ok(())
}
