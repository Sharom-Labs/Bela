//! `Expr`'s series methods with SymPy's arguments (`series`, `nseries`,
//! `lseries`, `aseries`, `as_leading_term`, `leadterm`,
//! `extract_leading_order`, `is_meromorphic`, `as_coeff_exponent`):
//! sympified, with SymPy's defaults, then expanded natively.

use pyo3::prelude::*;

use crate::core::sympify::sympify_value;
use crate::series as native;

/// `sympify(v)`, `default` when it is absent.
fn arg<'py>(
    py: Python<'py>,
    v: Option<&Bound<'py, PyAny>>,
    default: i64,
) -> PyResult<Bound<'py, PyAny>> {
    match v {
        Some(v) => sympify_value(v),
        None => sympify_value(&default.into_pyobject(py)?.into_any()),
    }
}

/// `None` stays None, anything else is sympified.
fn opt<'py>(v: Option<&Bound<'py, PyAny>>) -> PyResult<Option<Bound<'py, PyAny>>> {
    match v {
        Some(v) if !v.is_none() => sympify_value(v).map(Some),
        _ => Ok(None),
    }
}

/// `int(n)`.
fn int(n: &Bound<'_, PyAny>) -> PyResult<i64> {
    n.py()
        .import("builtins")?
        .getattr("int")?
        .call1((n,))?
        .extract()
}

/// `e._eval_nseries(x, n, logx, cdir=0)`.
#[pyfunction]
#[pyo3(signature = (e, x, n, logx, cdir=None))]
fn eval_nseries<'py>(
    e: &Bound<'py, PyAny>,
    x: &Bound<'py, PyAny>,
    n: &Bound<'py, PyAny>,
    logx: Option<&Bound<'py, PyAny>>,
    cdir: Option<&Bound<'py, PyAny>>,
) -> PyResult<crate::Out> {
    let py = e.py();
    let (x, logx, cdir) = (sympify_value(x)?, opt(logx)?, arg(py, cdir, 0)?);
    native::eval_nseries_direct(py, e, &x, int(n)?, logx.as_ref(), &cdir)
}

/// `e._eval_as_leading_term(x, logx, cdir)`.
#[pyfunction]
#[pyo3(signature = (e, x, logx=None, cdir=None))]
fn eval_as_leading_term<'py>(
    e: &Bound<'py, PyAny>,
    x: &Bound<'py, PyAny>,
    logx: Option<&Bound<'py, PyAny>>,
    cdir: Option<&Bound<'py, PyAny>>,
) -> PyResult<crate::Out> {
    let py = e.py();
    let (logx, cdir) = (opt(logx)?, arg(py, cdir, 0)?);
    native::eval_as_leading_term(py, e, &sympify_value(x)?, logx.as_ref(), &cdir)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(eval_nseries, m)?)?;
    m.add_function(wrap_pyfunction!(eval_as_leading_term, m)?)?;
    Ok(())
}
