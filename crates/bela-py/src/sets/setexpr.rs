//! Bindings for `SetExpr` (`bela_sets::setexpr`).
use bela_sets::prelude::SetexprContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::super::{Out, ctx, err, require};

/// `SetExpr(set)`.
#[pyfunction]
fn _setexpr_new(set: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx().setexpr_new(&require(set)?).map(Out).map_err(err)
}

/// `_setexpr_apply_operation(op, x, y)`: `op` one of `"add"`, `"sub"`,
/// `"mul"`, `"div"` and `"pow"`.
#[pyfunction]
fn _setexpr_op(
    py: Python<'_>,
    op: &str,
    x: &Bound<'_, PyAny>,
    y: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let op =
        bela_sets::slim_t1::set_operation(op).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let (x, y) = (require(x)?, require(y)?);
    let c = ctx();
    py.detach(|| c.setexpr_apply(op, &x, &y))
        .map(Out)
        .map_err(err)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_setexpr_new, m)?)?;
    m.add_function(wrap_pyfunction!(_setexpr_op, m)?)?;
    Ok(())
}
