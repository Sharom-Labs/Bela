//! `UnevaluatedExpr`: its constructor and `doit`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};

use crate::core::sympify::sympify_strict;
use crate::{Out, ctx, err, require};

/// `UnevaluatedExpr.__new__(cls, arg, **kwargs)`: `arg`, `_sympify`d.
#[pyfunction]
#[pyo3(signature = (_cls, arg, **kwargs))]
fn unevaluated_expr_new(
    _cls: &Bound<'_, PyType>,
    arg: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Out> {
    // `Basic.__new__(cls, *args)` takes no keywords.
    if let Some(k) = kwargs.and_then(|k| k.keys().iter().next()) {
        return Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "Basic.__new__() got an unexpected keyword argument '{k}'"
        )));
    }
    let arg = require(&sympify_strict(arg)?)?;
    ctx().unevaluated_expr(&arg).map(Out).map_err(err)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(unevaluated_expr_new, m)?)?;
    Ok(())
}
