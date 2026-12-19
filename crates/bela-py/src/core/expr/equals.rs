//! `Expr._random` (`Expr.equals` and the `is_constant` methods are shared
//! native operations: `bela_native::ops::expr_equals`).
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use pyo3::prelude::*;

use crate::require;

/// `e._random(n, re_min, im_min, re_max, im_max)`: the value of `e` at a
/// random point in the bounds, or None.
#[pyfunction]
#[pyo3(signature = (e, n, re_min, im_min, re_max, im_max))]
fn random_eval(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    n: Option<i64>,
    re_min: f64,
    im_min: f64,
    re_max: f64,
    im_max: f64,
) -> PyResult<Option<crate::wrappers::Out>> {
    let e = require(e)?;
    let bounds = (re_min, im_min, re_max, im_max);
    py.detach(|| e.context().random_eval(&e, n, bounds))
        .map(|v| v.map(crate::wrappers::Out))
        .map_err(crate::err)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(random_eval, m)?)?;
    Ok(())
}
