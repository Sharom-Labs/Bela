//! Bindings for `bela_core::build::series`: `Order`, series, leading
//! terms and limits. The extension module `sympy_bela._sympy_bela.series` holds
//! what `python/sympy_bela/series` binds to its classes (`order_class`, `limits`).

use pyo3::prelude::*;

mod formal;
mod fourier;
mod limits;
mod order_class;
mod sequences;

use super::{Out, err, require, take_callback_error};
use bela_core::Expr;

fn opt(x: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Expr>> {
    x.map(require).transpose()
}

fn done<T>(py_r: bela_core::Result<T>) -> PyResult<T> {
    take_callback_error()?;
    py_r.map_err(err)
}

/// `Order(expr, *zip(variables, point))`; `vp = None` for `Order(expr)`.
#[pyfunction]
#[pyo3(signature = (expr, vp = None))]
fn order(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    vp: Option<Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)>>,
) -> PyResult<Out> {
    let e = require(expr)?;
    let vp = vp
        .map(|v| {
            v.iter()
                .map(|(a, b)| Ok((require(a)?, require(b)?)))
                .collect::<PyResult<Vec<_>>>()
        })
        .transpose()?;
    let r = py.detach(|| e.context().order(&e, vp.as_deref()));
    done(r).map(Out)
}

/// `o.contains(expr)`: True, False or None.
#[pyfunction]
fn order_contains(
    py: Python<'_>,
    o: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
) -> PyResult<Option<bool>> {
    let (o, e) = (require(o)?, require(expr)?);
    let r = py.detach(|| o.context().order_contains(&o, &e));
    done(r)
}

/// `e._eval_nseries(x, n, logx, cdir)`.
pub(crate) fn eval_nseries_direct(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    n: i64,
    logx: Option<&Bound<'_, PyAny>>,
    cdir: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let (e, x, logx, cdir) = (require(e)?, require(x)?, opt(logx)?, require(cdir)?);
    let r = py.detach(|| {
        e.context()
            .eval_nseries_direct(&e, &x, n, logx.as_ref(), &cdir)
    });
    done(r).map(Out)
}

/// `e.as_leading_term(*symbols, logx=logx, cdir=cdir)`.
#[pyfunction]
pub(crate) fn as_leading_term(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    symbols: Vec<Bound<'_, PyAny>>,
    logx: Option<&Bound<'_, PyAny>>,
    cdir: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let e = require(e)?;
    let syms = symbols.iter().map(require).collect::<PyResult<Vec<_>>>()?;
    let (logx, cdir) = (opt(logx)?, require(cdir)?);
    let r = py.detach(|| e.context().as_leading_term(&e, &syms, logx.as_ref(), &cdir));
    done(r).map(Out)
}

/// `e.leadterm(x, logx=logx, cdir=cdir)`.
#[pyfunction]
pub(crate) fn leadterm(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    logx: Option<&Bound<'_, PyAny>>,
    cdir: &Bound<'_, PyAny>,
) -> PyResult<(Out, Out)> {
    let (e, x, logx, cdir) = (require(e)?, require(x)?, opt(logx)?, require(cdir)?);
    let r = py.detach(|| e.context().leadterm(&e, &x, logx.as_ref(), &cdir));
    done(r).map(|(a, b)| (Out(a), Out(b)))
}

/// `Limit(e, z, z0, dir)`, unevaluated.
#[pyfunction]
fn limit_node(
    e: &Bound<'_, PyAny>,
    z: &Bound<'_, PyAny>,
    z0: &Bound<'_, PyAny>,
    dir: &str,
) -> PyResult<Out> {
    let (e, z, z0) = (require(e)?, require(z)?, require(z0)?);
    done(e.context().limit_node(&e, &z, &z0, dir)).map(Out)
}

/// `gruntz(e, z, z0, dir)`.
#[doc = bela_docs::sympy__series__gruntz__gruntz!()]
#[pyfunction]
fn gruntz(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    z: &Bound<'_, PyAny>,
    z0: &Bound<'_, PyAny>,
    dir: &str,
) -> PyResult<Out> {
    let (e, z, z0) = (require(e)?, require(z)?, require(z0)?);
    let r = py.detach(|| e.context().gruntz(&e, &z, &z0, dir));
    done(r).map(Out)
}

type Vp = Vec<(Out, Out)>;

fn vp_in(v: Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)>) -> PyResult<Vec<(Expr, Expr)>> {
    v.iter()
        .map(|(a, b)| Ok((require(a)?, require(b)?)))
        .collect()
}

/// `o.as_expr_variables(order_symbols)`.
#[pyfunction]
fn order_as_expr_variables(
    o: &Bound<'_, PyAny>,
    order_symbols: Option<Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)>>,
) -> PyResult<(Out, Vp)> {
    let o = require(o)?;
    let os = order_symbols.map(vp_in).transpose()?;
    let r = o.context().order_as_expr_variables_pub(&o, os);
    done(r).map(|(e, vp)| {
        (
            Out(e),
            vp.into_iter().map(|(a, b)| (Out(a), Out(b))).collect(),
        )
    })
}

/// `e._eval_as_leading_term(x, logx, cdir)`.
#[pyfunction]
pub(crate) fn eval_as_leading_term(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    logx: Option<&Bound<'_, PyAny>>,
    cdir: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let (e, x, logx, cdir) = (require(e)?, require(x)?, opt(logx)?, require(cdir)?);
    let r = py.detach(|| {
        e.context()
            .eval_as_leading_term_pub(&e, &x, logx.as_ref(), &cdir)
    });
    done(r).map(Out)
}

/// `f.taylor_term(n, x, *previous_terms)` of the built-in function `name`
/// (`prev` is the last previous term).
#[pyfunction]
#[pyo3(signature = (name, n, x, prev = None))]
pub(crate) fn taylor_term(
    py: Python<'_>,
    name: &str,
    n: i64,
    x: &Bound<'_, PyAny>,
    prev: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let (x, prev) = (require(x)?, opt(prev)?);
    let r = py.detach(|| x.context().taylor_term_of(name, n, &x, prev.as_ref()));
    done(r).map(Out)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(m, "series", |s| {
        order_class::register(s)?;
        sequences::register(s)?;
        fourier::register(s)?;
        formal::register(s)?;
        limits::register(s)
    })?;
    m.add_function(wrap_pyfunction!(taylor_term, m)?)?;
    m.add_function(wrap_pyfunction!(order_as_expr_variables, m)?)?;
    m.add_function(wrap_pyfunction!(eval_as_leading_term, m)?)?;
    m.add_function(wrap_pyfunction!(order, m)?)?;
    m.add_function(wrap_pyfunction!(order_contains, m)?)?;
    m.add_function(wrap_pyfunction!(as_leading_term, m)?)?;
    m.add_function(wrap_pyfunction!(leadterm, m)?)?;
    m.add_function(wrap_pyfunction!(limit_node, m)?)?;
    m.add_function(wrap_pyfunction!(gruntz, m)?)?;
    Ok(())
}
