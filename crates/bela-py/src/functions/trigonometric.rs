//! The methods of the trigonometric function classes that aren't plain
//! built-in function behavior (`TrigonometricFunction.period`), in
//! `sympy_bela._sympy_bela.functions.elementary`.
//!
//! `python/sympy_bela/functions/elementary/trigonometric.py` binds them.
#[allow(unused_imports)]
use bela_sets::prelude::*;

use pyo3::prelude::*;

use crate::{Out, ctx, err, require};

/// `f.period(symbol=None)` of a `TrigonometricFunction`.
#[pyfunction]
#[pyo3(signature = (f, symbol=None))]
fn trig_period(f: &Bound<'_, PyAny>, symbol: Option<&Bound<'_, PyAny>>) -> PyResult<Out> {
    let f = require(f)?;
    let symbol = match symbol {
        Some(s) if !s.is_none() => Some(crate::core::sympify::sympify_expr(s)?),
        _ => None,
    };
    ctx()
        .trig_function_period(&f, symbol.as_ref())
        .map(Out)
        .map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(trig_period, m)?)?;
    Ok(())
}
