//! `Basic._rewrite` and `Basic._eval_rewrite` (the Python entry points of
//! SymPy's rewrite machinery that subclasses call): both run the shared
//! kernel's functions (`bela_native::ops::basic::rewrite`), the one
//! implementation behind the table's `Basic.rewrite`.

use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_native::Value;
use bela_native::ops::basic::rewrite;

use crate::native::{to_value, value_to_py, with_ctx};

/// A Python mapping of hints as `(name, value)` pairs.
fn hints(h: &Bound<'_, PyDict>) -> PyResult<Vec<(String, Value)>> {
    h.iter()
        .map(|(k, v)| Ok((k.extract::<String>()?, to_value(&v)?)))
        .collect()
}

/// `e._rewrite(pattern, rule, method, **hints)`.
#[pyfunction]
#[pyo3(name = "_rewrite")]
fn rewrite_py<'py>(
    e: &Bound<'py, PyAny>,
    pattern: &Bound<'py, PyAny>,
    rule: &Bound<'py, PyAny>,
    method: &str,
    h: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let pattern = pattern
        .try_iter()?
        .map(|p| to_value(&p?))
        .collect::<PyResult<Vec<_>>>()?;
    let (e, rule, h) = (to_value(e)?, to_value(rule)?, hints(h)?);
    let r = with_ctx(py, |ctx| {
        rewrite::rewrite_node(ctx, &e, &pattern, &rule, method, h)
    })?;
    value_to_py(py, r, None)
}

/// `e._eval_rewrite(rule, args, **hints)`: bela's `_eval_rewrite_as_<rule>`
/// of this node's class, applied to `args`; None when there is none.
#[pyfunction]
#[pyo3(name = "_eval_rewrite")]
fn eval_rewrite<'py>(
    e: &Bound<'py, PyAny>,
    rule: &Bound<'py, PyAny>,
    args: &Bound<'py, PyAny>,
    h: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let args = args
        .try_iter()?
        .map(|a| to_value(&a?))
        .collect::<PyResult<Vec<_>>>()?;
    let (e, rule, h) = (to_value(e)?, to_value(rule)?, hints(h)?);
    let r = with_ctx(py, |ctx| rewrite::eval_rewrite(ctx, &e, &rule, &args, &h))?;
    value_to_py(py, r, None)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(rewrite_py, m)?)?;
    m.add_function(wrap_pyfunction!(eval_rewrite, m)?)?;
    Ok(())
}
