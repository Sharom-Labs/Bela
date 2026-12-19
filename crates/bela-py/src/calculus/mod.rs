//! Bindings for `bela_core::calculus`, used by `python/sympy_bela/calculus/`.
//! The Python side validates the arguments.
#[allow(unused_imports)]
use bela_series::prelude::*;

use pyo3::prelude::*;
use bela_series::finite_diff::Points;

use super::{Out, ctx, err, exprs, require};

mod accumbounds;

fn points(p: &Bound<'_, PyAny>, is_list: bool) -> PyResult<Points> {
    Ok(if is_list {
        Points::List(exprs(p)?)
    } else {
        Points::Step(require(p)?)
    })
}

/// `_as_finite_diff(derivative, points, x0, wrt)`; `is_list` tells whether
/// `points` is a sequence of points or a step.
#[pyfunction]
#[pyo3(signature = (derivative, points_, is_list, x0, wrt))]
fn _as_finite_diff(
    derivative: &Bound<'_, PyAny>,
    points_: &Bound<'_, PyAny>,
    is_list: bool,
    x0: Option<&Bound<'_, PyAny>>,
    wrt: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let d = require(derivative)?;
    let p = points(points_, is_list)?;
    let x0 = x0.map(require).transpose()?;
    let wrt = wrt.map(require).transpose()?;
    ctx()
        .as_finite_diff(&d, &p, x0.as_ref(), wrt.as_ref())
        .map(Out)
        .map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    accumbounds::register(m)?;
    crate::native::add_functions(
        m,
        &[
            "singularities",
            "is_increasing",
            "is_strictly_increasing",
            "is_decreasing",
            "is_strictly_decreasing",
            "is_monotonic",
            "continuous_domain",
            "function_range",
            "not_empty_in",
            "periodicity",
            "lcim",
            "stationary_points",
            "maximum",
            "minimum",
            "finite_diff_weights",
            "apply_finite_diff",
        ],
    )?;
    m.add_function(wrap_pyfunction!(_as_finite_diff, m)?)?;
    Ok(())
}
