//! Bindings for `bela_integrals::transforms`, used by
//! `python/sympy_bela/integrals/transforms.py`.
#[allow(unused_imports)]
use bela_integrals::prelude::*;

use pyo3::prelude::*;

use super::super::{Out, ctx, err, require, take_callback_error};

/// Symbol-set transport for both built-in and abstract transform shells.
#[pyfunction]
fn _transform_free_symbols<'py>(
    py: Python<'py>,
    function: &Bound<'_, PyAny>,
    variable: &Bound<'_, PyAny>,
    target: &Bound<'_, PyAny>,
) -> PyResult<Bound<'py, pyo3::types::PySet>> {
    let function = require(function)?;
    let variable = require(variable)?;
    let target = require(target)?;
    let symbols = function
        .context()
        .transform_free_symbols(&function, &variable, &target);
    take_callback_error()?;
    pyo3::types::PySet::new(py, symbols.into_iter().map(Out))
}

/// `_fast_inverse_laplace(e, s, t)`.
#[pyfunction]
fn _fast_inverse_laplace(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    s: &Bound<'_, PyAny>,
    t: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let (e, s, t) = (require(e)?, require(s)?, require(t)?);
    let r = py.detach(|| ctx().fast_inverse_laplace(&e, &s, &t));
    r.map(Out).map_err(err)
}

/// `_simplifyconds(expr, s, a)`.
#[pyfunction]
fn _laplace_simplifyconds(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    s: &Bound<'_, PyAny>,
    a: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let (e, s, a) = (require(e)?, require(s)?, require(a)?);
    let r = py.detach(|| ctx().laplace_simplifyconds(&e, &s, &a));
    r.map(Out).map_err(err)
}

/// `_laplace_deep_collect(f, t)`.
#[pyfunction]
fn _laplace_deep_collect(
    py: Python<'_>,
    f: &Bound<'_, PyAny>,
    t: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let f = require(f)?;
    let t = require(t)?;
    let r = py.detach(|| ctx().laplace_deep_collect(&f, &t));
    r.map(Out).map_err(err)
}

/// `IntegralTransform.as_integral`.
#[pyfunction]
fn _transform_as_integral(py: Python<'_>, e: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let e = require(e)?;
    let r = py.detach(|| ctx().transform_as_integral(&e));
    Ok(r.map_err(err)?.map(Out))
}

/// The `_none_sentinel` dummy of `InverseMellinTransform` or
/// `InverseLaplaceTransform`.
#[pyfunction]
fn _transform_none_sentinel(class: &str) -> PyResult<Out> {
    Ok(Out(bela_integrals::transforms::none_sentinel(
        ctx(),
        transform(class)?,
    )))
}

fn transform(class: &str) -> PyResult<bela_core::Func> {
    bela_integrals::slim_ca1::transform(class).map_err(err)
}

/// The `_c` contour dummy of `InverseMellinTransform` or
/// `InverseLaplaceTransform`.
#[pyfunction]
fn _transform_contour(class: &str) -> PyResult<Out> {
    Ok(Out(bela_integrals::transforms::contour_c(
        ctx(),
        transform(class)?,
    )))
}

/// The variable, frequency, and both normalization constants of the Fourier kernel.
#[pyfunction]
#[pyo3(signature = (f, x, k, a, b, name, simplify = true))]
fn _fourier_transform(
    f: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    k: &Bound<'_, PyAny>,
    a: &Bound<'_, PyAny>,
    b: &Bound<'_, PyAny>,
    name: &str,
    simplify: bool,
) -> PyResult<(Out, Out)> {
    use crate::core::sympify::sympify_expr;
    let py = f.py();
    let (f, x, k, a, b) = (
        sympify_expr(f)?,
        sympify_expr(x)?,
        sympify_expr(k)?,
        sympify_expr(a)?,
        sympify_expr(b)?,
    );
    let result = py.detach(|| {
        bela_integrals::transforms::fourier::fourier_kernel(
            ctx(),
            &f,
            &x,
            &k,
            [a, b],
            name,
            simplify,
        )
    });
    take_callback_error()?;
    let (value, condition) = result.map_err(err)?;
    Ok((Out(value), Out(condition)))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_transform_free_symbols, m)?)?;
    m.add_function(wrap_pyfunction!(_transform_none_sentinel, m)?)?;
    m.add_function(wrap_pyfunction!(_transform_contour, m)?)?;
    m.add_function(wrap_pyfunction!(_transform_as_integral, m)?)?;
    m.add_function(wrap_pyfunction!(_laplace_deep_collect, m)?)?;
    m.add_function(wrap_pyfunction!(_laplace_simplifyconds, m)?)?;
    m.add_function(wrap_pyfunction!(_fast_inverse_laplace, m)?)?;
    m.add_function(wrap_pyfunction!(_fourier_transform, m)?)?;
    Ok(())
}
