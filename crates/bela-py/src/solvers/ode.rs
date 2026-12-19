//! Thin bindings to the native ODE solvers (`bela_ode::ode`),
//! used by `python/sympy_bela/solvers/ode/`.

use pyo3::prelude::*;
use bela_core::Expr;
use bela_ode::ode::{self};

use super::super::{Out, ctx, err, exprs, require};

fn opt_expr(o: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Expr>> {
    match o {
        Some(v) if !v.is_none() => Ok(Some(require(v)?)),
        _ => Ok(None),
    }
}

fn outs(v: Vec<Expr>) -> Vec<Out> {
    v.into_iter().map(Out).collect()
}

/// `_preprocess(expr, func)`.
#[pyfunction]
#[pyo3(signature = (expr, func=None))]
fn _ode_preprocess(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    func: Option<&Bound<'_, PyAny>>,
) -> PyResult<(Out, Out)> {
    let e = require(expr)?;
    let f = opt_expr(func)?;
    let (a, b) = py
        .detach(|| ode::preprocess(ctx(), &e, f.as_ref()))
        .map_err(err)?;
    Ok((Out(a), Out(b)))
}

/// `LinearCoefficients._linear_coeff_match(expr, func)`.
#[pyfunction]
fn _ode_linear_coeff_match(
    expr: &Bound<'_, PyAny>,
    func: &Bound<'_, PyAny>,
) -> PyResult<Option<(Out, Out)>> {
    let (e, f) = (require(expr)?, require(func)?);
    ode::single::linear_coeff_match(ctx(), &e, &f)
        .map(|r| r.map(|(a, b)| (Out(a), Out(b))))
        .map_err(err)
}

/// `allhints`.
#[pyfunction]
fn _ode_allhints() -> Vec<&'static str> {
    ode::ALLHINTS.to_vec()
}

/// `_remove_redundant_solutions(eq, solns, order, var)`.
#[pyfunction]
fn _remove_redundant_solutions(
    py: Python<'_>,
    eq: &Bound<'_, PyAny>,
    solns: &Bound<'_, PyAny>,
    order: usize,
    var: &Bound<'_, PyAny>,
) -> PyResult<Vec<Out>> {
    let (e, s, v) = (require(eq)?, exprs(solns)?, require(var)?);
    py.detach(|| ode::simp::remove_redundant_solutions(ctx(), &e, s, order, &v))
        .map(outs)
        .map_err(err)
}

/// `_undetermined_coefficients_match(expr, x, func, eq_homogeneous)`:
/// the trial set, or `None` when the test fails.
#[pyfunction]
#[pyo3(signature = (expr, x, func=None, eq_homogeneous=None))]
fn _undetermined_coefficients_match(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    func: Option<&Bound<'_, PyAny>>,
    eq_homogeneous: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<Vec<Out>>> {
    let (e, x) = (require(expr)?, require(x)?);
    let f = opt_expr(func)?;
    let h = opt_expr(eq_homogeneous)?;
    let r = py
        .detach(|| {
            let hom = match (&f, &h) {
                (Some(f), Some(h)) => Some((f, h)),
                _ => None,
            };
            ode::nonhomogeneous::undetermined_coefficients_match(ctx(), &e, &x, hom)
        })
        .map_err(err)?;
    Ok(r.map(outs))
}

/// `checkpdesol(pde, sol, func, solve_for_func)` for one solution.
#[pyfunction]
fn _checkpdesol(
    py: Python<'_>,
    pde: &Bound<'_, PyAny>,
    sol: &Bound<'_, PyAny>,
    func: &Bound<'_, PyAny>,
    solve_for_func: bool,
) -> PyResult<Vec<(bool, Out)>> {
    let (p, s, f) = (require(pde)?, require(sol)?, require(func)?);
    let r = py
        .detach(|| bela_ode::pde::checkpdesol(ctx(), &p, &s, &f, solve_for_func))
        .map_err(err)?;
    Ok(r.into_iter().map(|(a, b)| (a, Out(b))).collect())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_checkpdesol, m)?)?;

    m.add_function(wrap_pyfunction!(_ode_preprocess, m)?)?;
    m.add_function(wrap_pyfunction!(_remove_redundant_solutions, m)?)?;
    m.add_function(wrap_pyfunction!(_undetermined_coefficients_match, m)?)?;
    m.add_function(wrap_pyfunction!(_ode_allhints, m)?)?;
    m.add_function(wrap_pyfunction!(_ode_linear_coeff_match, m)?)?;
    Ok(())
}
