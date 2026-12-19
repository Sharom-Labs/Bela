//! Thin bindings to the native Mellin/Meijer integration engine.
use super::super::{Out, ctx, err, require, take_callback_error};
use pyo3::prelude::*;
use bela_integrals::meijer::Rewrite;
#[allow(unused_imports)]
use bela_integrals::prelude::*;
type Terms = Vec<(Py<PyAny>, Py<PyAny>, Out)>;
fn term_output(py: Python<'_>, e: bela_core::Expr, literal: bool) -> PyResult<Py<PyAny>> {
    if literal {
        let n = e
            .as_number()
            .and_then(|v| v.as_integer())
            .and_then(|v| v.to_i64())
            .ok_or_else(|| {
                pyo3::exceptions::PyValueError::new_err("literal Meijer term must be an integer")
            })?;
        Ok(n.into_pyobject(py)?.into_any().unbind())
    } else {
        Ok(Out(e).into_pyobject(py)?.into_any().unbind())
    }
}
fn rewrite(py: Python<'_>, r: Rewrite) -> PyResult<(Terms, Py<PyAny>)> {
    let mut out = vec![];
    for t in r.terms {
        out.push((
            term_output(py, t.coefficient, t.coefficient_is_literal)?,
            term_output(py, t.exponent, t.exponent_is_literal)?,
            Out(t.g.expr(ctx()).map_err(err)?),
        ));
    }
    let q = if r.condition_is_literal {
        (r.condition == ctx().boolean(true))
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()
    } else {
        Out(r.condition).into_pyobject(py)?.into_any().unbind()
    };
    Ok((out, q))
}
#[pyfunction]
fn _meijer_rewrite_single(
    py: Python<'_>,
    f: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    recursive: bool,
) -> PyResult<Option<(Terms, Py<PyAny>)>> {
    let (f, x) = (require(f)?, require(x)?);
    bela_integrals::clear_stale_errors();
    let r = py.detach(|| ctx().meijer_rewrite_single_mode(&f, &x, recursive));
    take_callback_error()?;
    r.map_err(err)?.map(|r| rewrite(py, r)).transpose()
}
#[pyfunction]
#[allow(clippy::type_complexity)]
fn _meijer_rewrite1(
    py: Python<'_>,
    f: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    recursive: bool,
) -> PyResult<Option<(Out, Out, Terms, Py<PyAny>)>> {
    let (f, x) = (require(f)?, require(x)?);
    bela_integrals::clear_stale_errors();
    let r = py.detach(|| ctx().meijer_rewrite1_mode(&f, &x, recursive));
    take_callback_error()?;
    r.map_err(err)?
        .map(|r| {
            let (v, q) = rewrite(py, r.rewrite)?;
            Ok((Out(r.coefficient), Out(r.power), v, q))
        })
        .transpose()
}
#[pyfunction]
fn _meijer_inflate(py: Python<'_>, g: &Bound<'_, PyAny>, n: i64) -> PyResult<Option<(Out, Out)>> {
    let g = require(g)?;
    bela_integrals::clear_stale_errors();
    let r = py.detach(|| ctx().meijer_inflate(&g, n));
    take_callback_error()?;
    Ok(r.map_err(err)?.map(|(a, b)| (Out(a), Out(b))))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_meijer_lookup, m)?)?;
    m.add_function(wrap_pyfunction!(_meijer_rewrite_single, m)?)?;
    m.add_function(wrap_pyfunction!(_meijer_rewrite1, m)?)?;
    m.add_function(wrap_pyfunction!(_meijer_inflate, m)?)?;
    Ok(())
}

#[pyfunction]
#[allow(clippy::type_complexity)]
fn _meijer_lookup(
    py: Python<'_>,
    z: &Bound<'_, PyAny>,
) -> PyResult<Vec<(Vec<String>, Out, Vec<(Out, Out)>, Py<PyAny>)>> {
    let z = require(z)?;
    bela_integrals::clear_stale_errors();
    let r = py.detach(|| ctx().meijer_lookup(&z));
    take_callback_error()?;
    r.map_err(err)?
        .into_iter()
        .map(|(k, f, t, q, literal)| {
            let q = if literal {
                (q == ctx().boolean(true))
                    .into_pyobject(py)?
                    .to_owned()
                    .into_any()
                    .unbind()
            } else {
                Out(q).into_pyobject(py)?.into_any().unbind()
            };
            Ok((
                k,
                Out(f),
                t.into_iter().map(|(a, b)| (Out(a), Out(b))).collect(),
                q,
            ))
        })
        .collect()
}
