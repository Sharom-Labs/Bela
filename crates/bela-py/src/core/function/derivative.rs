//! `Derivative` and `Subs`: their construction (the `(variable, count)`
//! forms `Derivative.__new__` accepts) and properties, and `diff`.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
use bela_core::order::sympy_args;
use bela_core::{Expr, Node, Number};

use crate::core::classes;
use crate::{Out, ctx, err, require};

/// Whether `v` is a tuple, a list or a `Tuple`.
fn is_sequence(v: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(v.is_instance_of::<PyTuple>()
        || v.is_instance_of::<PyList>()
        || v.is_instance(&classes::tuple(v.py())?)?)
}

/// `Derivative.__new__(cls, expr, *variables, **kwargs)` (the shared
/// kernel's `derivative_new`).
#[pyfunction]
#[pyo3(signature = (_cls, expr, *variables, **kwargs))]
fn derivative_new<'py>(
    _cls: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    variables: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = expr.py();
    let derivative = _cls.is(&classes::derivative(py)?);
    let (vars, kw) = crate::native::values(variables, kwargs)?;
    let expr = crate::native::to_value(expr)?;
    let r = crate::native::with_ctx(py, |c| {
        bela_native::ops::calculus::derivative_new(c, expr, vars, kw, derivative)
    })?;
    crate::native::value_to_py(py, r, None)
}

/// A derivative's `(variable, count)` pairs.
fn pairs(e: &Bound<'_, PyAny>) -> PyResult<Vec<(Expr, Expr)>> {
    Ok(sympy_args(&require(e)?)
        .into_iter()
        .skip(1)
        .filter_map(|p| match &sympy_args(&p)[..] {
            [v, c] => Some((v.clone(), c.clone())),
            _ => None,
        })
        .collect())
}

/// `Derivative.variables`: each variable repeated by its count.
#[pyfunction]
fn derivative_variables<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let mut out = Vec::new();
    for (v, c) in pairs(e)? {
        let Node::Number(Number::Integer(n)) = c.node() else {
            return Err(PyTypeError::new_err(
                "Cannot give expansion for symbolic count.",
            ));
        };
        let n = n.to_i64().unwrap_or(0).max(0);
        for _ in 0..n {
            out.push(Out(v.clone()));
        }
    }
    PyTuple::new(e.py(), out)
}

/// `Derivative._diff_wrt`: `self.expr._diff_wrt and isinstance(self.doit(),
/// Derivative)` (one can differentiate with respect to `Derivative(f(x),
/// x)` but not `Derivative(x**2, x)`).
#[pyfunction]
fn derivative_diff_wrt(e: &Bound<'_, PyAny>) -> PyResult<bool> {
    ctx().diff_wrt(&require(e)?).map_err(err)
}

/// `Derivative._wrt_variables`: the variables, once each.
#[pyfunction]
fn derivative_wrt_variables(e: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    Ok(pairs(e)?.into_iter().map(|(v, _)| Out(v)).collect())
}

/// `Derivative._sort_variable_count(vc)`: the `(variable, count)` pairs
/// as `Tuple`s in canonical order, adjacent equal variables merged.
#[pyfunction]
fn derivative_sort_variable_count(vc: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let c = ctx();
    let mut pairs = vec![];
    for item in vc.try_iter()? {
        let item = item?;
        let (v, n): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item.extract()?;
        pairs.push((
            crate::core::sympify::sympify_expr(&v)?,
            crate::core::sympify::sympify_expr(&n)?,
        ));
    }
    let sorted = c.derivative_sort_variable_count(pairs).map_err(err)?;
    sorted
        .into_iter()
        .map(|(v, n)| c.tuple(&[v, n]).map(Out).map_err(err))
        .collect()
}

/// `Derivative._eval_derivative(v)`.
#[pyfunction]
fn derivative_eval_derivative(e: &Bound<'_, PyAny>, v: &Bound<'_, PyAny>) -> PyResult<Out> {
    let (d, v) = (require(e)?, crate::core::sympify::sympify_expr(v)?);
    ctx()
        .derivative_eval_derivative_by(&d, &v)
        .map(Out)
        .map_err(err)
}

/// `Derivative.derivative_count`: the sum of the counts.
#[pyfunction]
fn derivative_count(e: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx()
        .add(pairs(e)?.into_iter().map(|(_, c)| c))
        .map(Out)
        .map_err(err)
}

/// `values` as a list of expressions: a tuple, list or `Tuple` element by
/// element, anything else as one value.
fn one_or_many(values: &Bound<'_, PyAny>) -> PyResult<Vec<Expr>> {
    if is_sequence(values)? {
        values
            .try_iter()?
            .map(|v| crate::core::sympify::function_class::sympify_arg(&v?))
            .collect()
    } else {
        Ok(vec![crate::core::sympify::function_class::sympify_arg(
            values,
        )?])
    }
}

/// `Subs.__new__(cls, expr, variables, point)`.
#[pyfunction]
#[pyo3(signature = (_cls, expr, variables, point, **assumptions))]
fn subs_new(
    _cls: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
    variables: &Bound<'_, PyAny>,
    point: &Bound<'_, PyAny>,
    assumptions: Option<&Bound<'_, PyDict>>,
) -> PyResult<Out> {
    let _ = assumptions;
    let e = crate::core::sympify::sympify_expr(expr)?;
    ctx()
        .subs_node(&e, &one_or_many(variables)?, &one_or_many(point)?)
        .map(Out)
        .map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(derivative_new, m)?)?;
    m.add_function(wrap_pyfunction!(derivative_variables, m)?)?;
    m.add_function(wrap_pyfunction!(derivative_wrt_variables, m)?)?;
    m.add_function(wrap_pyfunction!(derivative_diff_wrt, m)?)?;
    m.add_function(wrap_pyfunction!(derivative_count, m)?)?;
    m.add_function(wrap_pyfunction!(derivative_sort_variable_count, m)?)?;
    m.add_function(wrap_pyfunction!(derivative_eval_derivative, m)?)?;
    m.add_function(wrap_pyfunction!(subs_new, m)?)?;
    crate::native::add_functions(m, &["diff"])?;
    Ok(())
}
