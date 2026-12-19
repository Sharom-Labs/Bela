//! Bindings for `CRootOf` (`bela_polytools`), used by
//! `python/sympy_bela/polys/rootoftools.py` (the constructors and class methods
//! are table operations).
use bela_polytools::prelude::RootofContext as _;
use bela_polytools::prelude::RootofEvalfContext as _;
use bela_polytools::prelude::RootsApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_rational::BigRational;
use pyo3::prelude::*;
use bela_polytools::rootof::Interval;

use super::{Out, PyPoly, ctx, err, require};

fn poly_of(obj: &Bound<'_, PyAny>) -> PyResult<bela_polytools::poly::Poly> {
    Ok(obj.cast::<PyPoly>()?.get().inner.clone())
}

fn to_rational(obj: Option<&Bound<'_, PyAny>>) -> PyResult<Option<BigRational>> {
    let Some(obj) = obj else { return Ok(None) };
    let e = require(obj)?;
    match e.as_number().and_then(|n| n.to_big_rational()) {
        Some(r) => Ok(Some(r)),
        None => Err(pyo3::exceptions::PyValueError::new_err(format!(
            "expected a rational tolerance, got {e}"
        ))),
    }
}

/// `r._get_interval()`: SymPy's `RealInterval` or `ComplexInterval`
/// (`sympy.polys.rootisolation`), with `QQ` endpoints.
#[pyfunction]
fn _crootof_interval<'py>(py: Python<'py>, r: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    use bela_polys_roots::RootInterval as R;
    let e = require(r)?;
    let i = py.detach(|| ctx().crootof_interval(&e)).map_err(err)?;
    let i = match i {
        Interval::Real(r) => R::Real(r),
        Interval::Complex(c) => R::Complex(c),
    };
    crate::polys::dense::roots::interval_object(py, i)
}

/// `r._reset()`.
#[pyfunction]
fn _crootof_reset(py: Python<'_>, r: &Bound<'_, PyAny>) -> PyResult<()> {
    let e = require(r)?;
    py.detach(|| ctx().crootof_reset(&e)).map_err(err)
}

/// `r.eval_rational(dx, dy, n)`.
#[pyfunction]
#[pyo3(signature = (r, dx, dy, n))]
fn _crootof_eval_rational(
    py: Python<'_>,
    r: &Bound<'_, PyAny>,
    dx: Option<&Bound<'_, PyAny>>,
    dy: Option<&Bound<'_, PyAny>>,
    n: i64,
) -> PyResult<Out> {
    let e = require(r)?;
    let (dx, dy) = (to_rational(dx)?, to_rational(dy)?);
    py.detach(|| ctx().crootof_eval_rational(&e, dx, dy, n))
        .map(Out)
        .map_err(err)
}

/// `poly in _reals_cache` (`complex` false) or `in _complexes_cache`.
#[pyfunction]
fn _rootof_cached(poly: &Bound<'_, PyAny>, complex: bool) -> PyResult<bool> {
    Ok(ctx().rootof_cached(&poly_of(poly)?, complex))
}

/// `_imag_count_of_factor(f)`.
#[pyfunction]
fn _rootof_imag_count(poly: &Bound<'_, PyAny>) -> PyResult<usize> {
    ctx().rootof_imag_count(&poly_of(poly)?).map_err(err)
}

/// `roots_<name>(f)` (`flag` is `roots_cubic`'s `trig`).
#[pyfunction]
fn _roots_named(
    py: Python<'_>,
    name: &str,
    f: &Bound<'_, PyAny>,
    flag: bool,
) -> PyResult<Vec<Out>> {
    let p = poly_of(f)?;
    py.detach(|| ctx().roots_named(name, &p, flag))
        .map(|v| v.into_iter().map(Out).collect())
        .map_err(err)
}

/// `preprocess_roots(f)`: `(coeff, poly)`.
#[pyfunction]
fn _preprocess_roots(py: Python<'_>, f: &Bound<'_, PyAny>) -> PyResult<(Out, PyPoly)> {
    let p = poly_of(f)?;
    let (c, q) = py.detach(|| ctx().preprocess_roots_pub(&p)).map_err(err)?;
    Ok((Out(c), PyPoly { inner: q }))
}

/// `_nsort(roots, separated)`.
#[pyfunction]
fn _nsort(roots: Vec<Bound<'_, PyAny>>, separated: bool) -> PyResult<(Vec<Out>, Vec<Out>)> {
    let rs = roots.iter().map(require).collect::<PyResult<Vec<_>>>()?;
    let (a, b) = ctx().nsort(&rs, separated).map_err(err)?;
    Ok((
        a.into_iter().map(Out).collect(),
        b.into_iter().map(Out).collect(),
    ))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_crootof_interval, m)?)?;
    m.add_function(wrap_pyfunction!(_crootof_reset, m)?)?;
    m.add_function(wrap_pyfunction!(_crootof_eval_rational, m)?)?;

    m.add_function(wrap_pyfunction!(_rootof_cached, m)?)?;
    m.add_function(wrap_pyfunction!(_rootof_imag_count, m)?)?;
    m.add_function(wrap_pyfunction!(_roots_named, m)?)?;
    m.add_function(wrap_pyfunction!(_preprocess_roots, m)?)?;
    m.add_function(wrap_pyfunction!(_nsort, m)?)?;
    Ok(())
}
