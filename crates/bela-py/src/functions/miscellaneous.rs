//! The functions of `sympy.functions.elementary.miscellaneous` beyond the
//! roots and `Min`/`Max` (`real_root`), and `Piecewise._eval_interval`, in
//! `sympy_bela._sympy_bela.functions.elementary`.
//!
//! `python/sympy_bela/functions/elementary/miscellaneous.py` binds them.
#[allow(unused_imports)]
use bela_integrals::prelude::*;

use pyo3::prelude::*;

use crate::{Out, ctx, err, require};

/// `Piecewise._eval_interval(x, a, b)` (`a` or `b` None for no limit).
#[pyfunction]
fn piecewise_eval_interval(
    e: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    a: Option<&Bound<'_, PyAny>>,
    b: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let lim = |v: Option<&Bound<'_, PyAny>>| -> PyResult<Option<bela_core::Expr>> {
        match v {
            Some(v) if !v.is_none() => Ok(Some(crate::core::sympify::sympify_expr(v)?)),
            _ => Ok(None),
        }
    };
    let (e, x) = (require(e)?, crate::core::sympify::sympify_expr(x)?);
    let (a, b) = (lim(a)?, lim(b)?);
    ctx()
        .eval_interval_of(&e, &x, a.as_ref(), b.as_ref())
        .map(Out)
        .map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(piecewise_eval_interval, m)?)?;
    Ok(())
}
