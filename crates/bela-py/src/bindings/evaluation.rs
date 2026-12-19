//! evaluation adapter support.

use crate::*;

/// `e.doit()`: evaluate the Derivative and Subs objects in `e`.
#[pyfunction]
pub(crate) fn doit(py: Python<'_>, e: &Bound<'_, PyAny>) -> PyResult<Out> {
    let e = require(e)?;
    let r = py.detach(|| e.context().doit(&e));
    take_callback_error()?;
    r.map(Out).map_err(err)
}

/// `s.doit(deep=deep)` of a `Subs`.
#[pyfunction]
pub(crate) fn subs_doit(py: Python<'_>, s: &Bound<'_, PyAny>, deep: bool) -> PyResult<Out> {
    let s = require(s)?;
    let r = py.detach(|| s.context().subs_doit_deep(&s, deep));
    take_callback_error()?;
    r.map(Out).map_err(err)
}

/// `e.free_symbols`, as a list.
#[pyfunction]
pub(crate) fn free_symbols(e: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let e = require(e)?;
    let symbols = e.context().free_symbols(&e);
    // Empty vectors must propagate callback errors too; do not rely on
    // expression conversion happening to observe the pending exception.
    take_callback_error()?;
    Ok(symbols.into_iter().map(Out).collect())
}

/// `e.evalf(n, subs, maxn, chop, strict)`, as `Base._evalf`; `chop` is
/// None (off), negative (on) or a tolerance.
pub(crate) fn evalf_node(
    e: &Expr,
    n: i64,
    subs: Option<Vec<(Expr, Expr)>>,
    maxn: i64,
    chop: Option<f64>,
    strict: bool,
    quad_osc: bool,
) -> PyResult<Out> {
    let chop = match chop {
        None => bela_core::Chop::Off,
        Some(t) if t < 0.0 => bela_core::Chop::On,
        Some(t) => bela_core::Chop::Tol(t),
    };
    let options = bela_core::EvalfOptions {
        maxn,
        chop,
        strict,
        subs,
        quad_osc,
    };
    ctx().evalf(e, n, &options).map(Out).map_err(evalf_err)
}

/// An evalf error as Python's exception (an error deferred during the
/// evaluation first).
pub(crate) fn evalf_err(e: bela_core::EvalfError) -> PyErr {
    {
        if let Some(d) = bela_core::take_pending_error() {
            return err(d);
        }
        match e {
            bela_core::EvalfError::PrecisionExhausted(m) => {
                pyo3::exceptions::PyArithmeticError::new_err(m)
            }
            bela_core::EvalfError::Value(m) => PyValueError::new_err(m),
            bela_core::EvalfError::Type(m) => PyTypeError::new_err(m),
            bela_core::EvalfError::Unsupported(m) => {
                pyo3::exceptions::PyNotImplementedError::new_err(format!("not supported: {m}"))
            }
            bela_core::EvalfError::NotImplemented(m) => {
                pyo3::exceptions::PyNotImplementedError::new_err(m)
            }
        }
    }
}

/// Parse SymPy-style derivative arguments: `x`, `x, y`, `x, 2`.
pub(crate) fn diff_vars(symbols: &Bound<'_, PyTuple>) -> PyResult<Vec<(Expr, usize)>> {
    let mut vars: Vec<(Expr, usize)> = Vec::new();
    for s in symbols.iter() {
        if s.is_instance_of::<pyo3::types::PyInt>() {
            let n: usize = s.extract()?;
            let Some(last) = vars.last_mut() else {
                return Err(PyTypeError::new_err(
                    "a derivative count must follow a symbol",
                ));
            };
            if n == 0 {
                return Err(PyValueError::new_err("derivative count must be positive"));
            }
            last.1 += n - 1;
        } else {
            vars.push((require(&s)?, 1));
        }
    }
    if vars.is_empty() {
        return Err(PyTypeError::new_err("diff() needs at least one symbol"));
    }
    Ok(vars)
}

pub(crate) fn diff_expr(py: Python<'_>, mut e: Expr, vars: Vec<(Expr, usize)>) -> PyResult<Out> {
    py.detach(|| {
        for (x, n) in &vars {
            for _ in 0..*n {
                e = diff::diff(&e, x)?;
            }
        }
        Ok(e)
    })
    .map(Out)
    .map_err(err)
}

/// Differentiate like SymPy: `diff(f, x)`, `diff(f, x, y)`, `diff(f, x, 2)`.
#[pyfunction]
#[pyo3(name = "diff", signature = (expr, *symbols))]
pub(crate) fn diff_fn(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    symbols: &Bound<'_, PyTuple>,
) -> PyResult<Out> {
    diff_expr(py, require(expr)?, diff_vars(symbols)?)
}

/// Jacobian of `outputs` with respect to `inputs`, as a list of rows.
/// `mode` is "auto", "forward" or "reverse".
#[pyfunction]
#[pyo3(signature = (outputs, inputs, mode = "auto"))]
pub(crate) fn jacobian(
    py: Python<'_>,
    outputs: &Bound<'_, PyAny>,
    inputs: &Bound<'_, PyAny>,
    mode: &str,
) -> PyResult<Vec<Vec<Out>>> {
    let mode = match mode {
        "auto" => JacobianMode::Auto,
        "forward" => JacobianMode::Forward,
        "reverse" => JacobianMode::Reverse,
        _ => {
            return Err(PyValueError::new_err(format!(
                "mode must be 'auto', 'forward' or 'reverse', not {mode:?}"
            )));
        }
    };
    let (outputs, inputs) = (exprs(outputs)?, exprs(inputs)?);
    let rows = py
        .detach(|| bela_codegen::jacobian(&outputs, &inputs, mode))
        .map_err(err)?;
    Ok(rows
        .into_iter()
        .map(|r| r.into_iter().map(Out).collect())
        .collect())
}

pub(crate) fn mapping(map: &Bound<'_, PyDict>) -> PyResult<ExprMap<Expr>> {
    map.iter()
        .map(|(k, v)| Ok((require(&k)?, matrices::require_sympified(&v)?)))
        .collect()
}

/// Replace subexpressions structurally (SymPy's `xreplace`) in each root.
#[pyfunction]
pub(crate) fn xreplace(
    py: Python<'_>,
    roots: &Bound<'_, PyAny>,
    map: &Bound<'_, PyDict>,
) -> PyResult<Vec<Out>> {
    let (roots, map) = (exprs(roots)?, mapping(map)?);
    let out = py
        .detach(|| subs::xreplace_user(&roots, &map))
        .map_err(err)?;
    Ok(out.into_iter().map(Out).collect())
}

/// Evaluate each root numerically, with `values` mapping symbols to floats.
#[pyfunction]
#[pyo3(name = "evaluate_floats")]
pub(crate) fn evaluate_floats(
    py: Python<'_>,
    roots: &Bound<'_, PyAny>,
    values: &Bound<'_, PyDict>,
) -> PyResult<Vec<f64>> {
    let roots = exprs(roots)?;
    let mut pairs: Vec<(Expr, f64)> = Vec::with_capacity(values.len());
    for (k, v) in values.iter() {
        let k = require(&k)?;
        if !matches!(k.node(), Node::Symbol(_)) {
            return Err(PyTypeError::new_err(format!(
                "evaluate() keys must be symbols, not {k}"
            )));
        }
        pairs.push((k, v.extract::<f64>()?));
    }
    py.detach(|| eval::evaluate_at(&roots, &pairs)).map_err(err)
}
