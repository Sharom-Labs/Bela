//! Thin bindings to the ODE system solvers
//! (`bela_ode::ode::systems`), used by
//! `python/sympy_bela/solvers/ode/systems.py`. Matrices cross as `(rows, cols,
//! entries)`.

use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_core::Expr;
use bela_core::matrix_data::Matrix;
use bela_ode::ode::systems::{self as sy};

use super::super::{Out, ctx, err, exprs, require};

type MatOut = (usize, usize, Vec<Out>);

fn mat_out(m: Matrix) -> MatOut {
    (m.rows, m.cols, m.data.into_iter().map(Out).collect())
}

fn mat_in(m: &Bound<'_, PyAny>) -> PyResult<Matrix> {
    let t = m.cast::<PyTuple>()?;
    let rows: usize = t.get_item(0)?.extract()?;
    let cols: usize = t.get_item(1)?.extract()?;
    let data = exprs(&t.get_item(2)?)?;
    Ok(Matrix::new(rows, cols, data))
}

fn outs(v: Vec<Expr>) -> Vec<Out> {
    v.into_iter().map(Out).collect()
}

/// `dsolve` of a system when `dsolve_system` can't: the legacy solvers.
#[pyfunction]
#[pyo3(signature = (eqs, funcs, ics))]
fn _dsolve_sys_legacy(
    py: Python<'_>,
    eqs: &Bound<'_, PyAny>,
    funcs: Option<&Bound<'_, PyAny>>,
    ics: &Bound<'_, PyAny>,
) -> PyResult<(bool, Vec<Out>)> {
    let e = exprs(eqs)?;
    let f = match funcs {
        Some(v) if !v.is_none() => Some(exprs(v)?),
        _ => None,
    };
    let mut i = vec![];
    for item in ics.try_iter()? {
        let item = item?;
        let tp = item.cast::<PyTuple>()?;
        i.push((require(&tp.get_item(0)?)?, require(&tp.get_item(1)?)?));
    }
    let (is_set, r) = py
        .detach(|| sy::legacy::dsolve_legacy(ctx(), &e, f.as_deref(), &i))
        .map_err(err)?;
    Ok((is_set, outs(r)))
}

#[pyfunction]
fn _is_commutative_anti_derivative(
    py: Python<'_>,
    a: &Bound<'_, PyAny>,
    t: &Bound<'_, PyAny>,
) -> PyResult<(MatOut, bool)> {
    let (a, t) = (mat_in(a)?, require(t)?);
    let (b, ok) = py
        .detach(|| sy::is_commutative_anti_derivative(ctx(), &a, &t))
        .map_err(err)?;
    Ok((mat_out(b), ok))
}

#[pyfunction]
fn _simpsol(py: Python<'_>, soleq: &Bound<'_, PyAny>) -> PyResult<Out> {
    let e = require(soleq)?;
    py.detach(|| sy::simp::simpsol_one(ctx(), &e))
        .map(Out)
        .map_err(err)
}

#[pyfunction]
fn _component_division(
    py: Python<'_>,
    eqs: &Bound<'_, PyAny>,
    funcs: &Bound<'_, PyAny>,
    t: &Bound<'_, PyAny>,
) -> PyResult<Vec<Vec<Vec<Out>>>> {
    let (e, f, t) = (exprs(eqs)?, exprs(funcs)?, require(t)?);
    let r = py
        .detach(|| sy::components::component_division(ctx(), &e, &f, &t))
        .map_err(err)?;
    Ok(r.into_iter()
        .map(|w| w.into_iter().map(outs).collect())
        .collect())
}

/// `_eqs2dict(eqs, funcs)`: `([(f, [deps])], [(f, eq)])`.
#[pyfunction]
#[allow(clippy::type_complexity)]
fn _eqs2dict(
    eqs: &Bound<'_, PyAny>,
    funcs: &Bound<'_, PyAny>,
) -> PyResult<(Vec<(Out, Vec<Out>)>, Vec<(Out, Out)>)> {
    let (e, f) = (exprs(eqs)?, exprs(funcs)?);
    let (m, o) = sy::components::eqs2dict(&e, &f).map_err(err)?;
    Ok((
        m.into_iter().map(|(k, v)| (Out(k), outs(v))).collect(),
        o.into_iter().map(|(k, v)| (Out(k), Out(v))).collect(),
    ))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_dsolve_sys_legacy, m)?)?;
    m.add_function(wrap_pyfunction!(_is_commutative_anti_derivative, m)?)?;
    m.add_function(wrap_pyfunction!(_simpsol, m)?)?;
    m.add_function(wrap_pyfunction!(_component_division, m)?)?;
    m.add_function(wrap_pyfunction!(_eqs2dict, m)?)?;
    Ok(())
}
