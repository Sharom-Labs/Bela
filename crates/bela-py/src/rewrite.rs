//! Bindings for `rewrite` and the `Piecewise` and logic helpers the
//! Python classes use.

use pyo3::prelude::*;
use bela_native::ops::slim_ca1_rewrite as kernel;

use super::{Out, PyExpr, err, require};

/// `e.rewrite(target)` for the targets bela supports (`tan`, `sin`, `cos`,
/// `atan`, `asin`, `acos`, `exp`, `log`); None for any other target.
/// `piecewise` is the hint of `rewrite(gamma, piecewise=...)`.
#[pyfunction]
#[pyo3(signature = (e, target, piecewise=true))]
fn _rewrite(e: PyRef<'_, PyExpr>, target: &str, piecewise: bool) -> PyResult<Option<Out>> {
    kernel::rewrite(&e.inner, target, piecewise)
        .map(|r| r.map(Out))
        .map_err(err)
}

/// `e._eval_rewrite_as_<target>(*args)`: bela's rule for the node `e`
/// applied to `args` (its rewritten arguments), or None where there is
/// none. `piecewise` is the hint of `rewrite(gamma, piecewise=...)`.
#[pyfunction]
#[pyo3(signature = (e, target, args, piecewise=true))]
fn _rewrite_rule(
    e: PyRef<'_, PyExpr>,
    target: &str,
    args: Vec<Bound<'_, PyAny>>,
    piecewise: bool,
) -> PyResult<Option<Out>> {
    rewrite_rule(&e.inner, target, &args, piecewise)
}

/// `_rewrite_rule` of the node `e`.
pub(crate) fn rewrite_rule(
    e: &bela_core::Expr,
    target: &str,
    args: &[Bound<'_, PyAny>],
    piecewise: bool,
) -> PyResult<Option<Out>> {
    if !kernel::supported(target) {
        return Ok(None);
    }
    let mut xs = Vec::with_capacity(args.len());
    for a in args {
        match require(a) {
            Ok(x) => xs.push(x),
            Err(_) => return Ok(None),
        }
    }
    kernel::rule(e, target, &xs, piecewise)
        .map(|r| r.map(Out))
        .map_err(err)
}

/// The condition of `ExprCondPair(expr, cond)` with a `Piecewise` in it:
/// folded, and written with `ITE`.
#[pyfunction]
fn _expr_cond(c: PyRef<'_, PyExpr>) -> PyResult<Out> {
    c.inner.context().expr_cond(&c.inner).map(Out).map_err(err)
}

/// `piecewise_fold(expr, evaluate)`.
#[pyfunction]
#[pyo3(signature = (e, evaluate=Some(true)))]
fn _piecewise_fold(e: PyRef<'_, PyExpr>, evaluate: Option<bool>) -> PyResult<Out> {
    e.inner
        .context()
        .piecewise_fold(&e.inner, evaluate)
        .map(Out)
        .map_err(err)
}

/// `to_nnf(e)`.
#[pyfunction]
fn _to_nnf(e: PyRef<'_, PyExpr>) -> PyResult<Out> {
    e.inner.context().to_nnf(&e.inner).map(Out).map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_rewrite, m)?)?;
    m.add_function(wrap_pyfunction!(_rewrite_rule, m)?)?;
    m.add_function(wrap_pyfunction!(_to_nnf, m)?)?;
    m.add_function(wrap_pyfunction!(_expr_cond, m)?)?;
    m.add_function(wrap_pyfunction!(_piecewise_fold, m)?)?;
    Ok(())
}
