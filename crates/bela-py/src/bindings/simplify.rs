//! simplify adapter support.
use bela_simplify::prelude::FuContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::*;

/// `_mask_nc(eq, name)`: `(expr, [(dummy, original)], nc_symbols)`.
#[pyfunction]
#[pyo3(signature = (x, name=None))]
#[allow(clippy::type_complexity)]
pub(crate) fn _mask_nc(
    py: Python<'_>,
    x: &Bound<'_, PyAny>,
    name: Option<String>,
) -> PyResult<(Out, Vec<(Out, Out)>, Vec<Out>)> {
    let e = require(x)?;
    let m = py
        .detach(|| e.context().mask_nc(&e, name.as_deref()))
        .map_err(err)?;
    Ok((
        Out(m.expr),
        m.reps.into_iter().map(|(a, b)| (Out(a), Out(b))).collect(),
        m.nc_syms.into_iter().map(Out).collect(),
    ))
}

/// `_sqrt_numeric_denest(a, b, r, d2)`.
#[pyfunction]
pub(crate) fn _sqrt_numeric_denest(
    a: &Bound<'_, PyAny>,
    b: &Bound<'_, PyAny>,
    r: &Bound<'_, PyAny>,
    d2: &Bound<'_, PyAny>,
) -> PyResult<Option<Out>> {
    let (a, b, r, d2) = (require(a)?, require(b)?, require(r)?, require(d2)?);
    Ok(a.context().sqrt_numeric_denest(&a, &b, &r, &d2).map(Out))
}

/// `_sqrt_match(p)`.
#[pyfunction]
pub(crate) fn _sqrt_match(p: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let p = require(p)?;
    let v = p.context().sqrt_match(&p).map_err(err)?;
    Ok(v.into_iter().map(Out).collect())
}

/// `sqrt_depth(p)`.
#[pyfunction]
pub(crate) fn sqrt_depth(p: &Bound<'_, PyAny>) -> PyResult<i64> {
    Ok(bela_core::build_sqrtdenest::sqrt_depth(&require(p)?))
}

/// One of the `TR*` rules of `sympy.simplify.fu` by name; `pow` is
/// `half` for `TR2i`.
#[pyfunction]
pub(crate) fn _fu_rule(
    py: Python<'_>,
    name: &str,
    x: &Bound<'_, PyAny>,
    max: i64,
    pow: bool,
) -> PyResult<Out> {
    let e = require(x)?;
    py.detach(|| e.context().fu_rule(name, &e, max, pow))
        .map(Out)
        .map_err(err)
}

/// `hyper_as_trig(expr)`: `(masked, dummy, [(dummy, trig), ...])`.
#[pyfunction]
#[allow(clippy::type_complexity)]
pub(crate) fn _hyper_as_trig(x: &Bound<'_, PyAny>) -> PyResult<(Out, Out, Vec<(Out, Out)>)> {
    let e = require(x)?;
    let (m, d, back) = e.context().hyper_as_trig_pub(&e).map_err(err)?;
    Ok((
        Out(m),
        Out(d),
        back.into_iter().map(|(a, b)| (Out(a), Out(b))).collect(),
    ))
}

/// The function `hyper_as_trig` returns.
#[pyfunction]
pub(crate) fn _hyper_as_trig_back(
    x: &Bound<'_, PyAny>,
    d: &Bound<'_, PyAny>,
    back: Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)>,
) -> PyResult<Out> {
    let e = require(x)?;
    let d = require(d)?;
    let back = back
        .iter()
        .map(|(a, b)| Ok((require(a)?, require(b)?)))
        .collect::<PyResult<Vec<_>>>()?;
    e.context()
        .hyper_as_trig_back_pub(&e, &d, &back)
        .map(Out)
        .map_err(err)
}

/// `_osborne(e, d)`, or `_osbornei(e, d)` with `inverse`.
#[pyfunction]
pub(crate) fn _osborne(e: &Bound<'_, PyAny>, d: &Bound<'_, PyAny>, inverse: bool) -> PyResult<Out> {
    let e = require(e)?;
    let d = require(d)?;
    e.context()
        .osborne_pub(&e, &d, inverse)
        .map(Out)
        .map_err(err)
}

/// `expand(e)`, with SymPy's default hints.
#[pyfunction]
pub(crate) fn expand(py: Python<'_>, x: &Bound<'_, PyAny>) -> PyResult<Out> {
    let e = require(x)?;
    py.detach(|| e.context().expand(&e)).map(Out).map_err(err)
}

/// `expand(e, deep, power_base, power_exp, mul, log, multinomial, basic,
/// complex, trig)`.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
pub(crate) fn expand_hints(
    py: Python<'_>,
    x: &Bound<'_, PyAny>,
    deep: bool,
    power_base: bool,
    power_exp: bool,
    mul: bool,
    log: bool,
    multinomial: bool,
    basic: bool,
    complex: bool,
    trig: bool,
    force: bool,
    factor: bool,
) -> PyResult<Out> {
    let e = require(x)?;
    let h = bela_core::Hints {
        deep,
        power_base,
        power_exp,
        mul,
        log,
        multinomial,
        basic,
        complex,
        trig,
        force,
        factor,
    };
    py.detach(|| e.context().expand_hints(&e, &h))
        .map(Out)
        .map_err(err)
}

/// `fraction(e, exact)`: the numerator and denominator of a product.
#[pyfunction]
pub(crate) fn _fraction(x: &Bound<'_, PyAny>, exact: bool) -> PyResult<(Out, Out)> {
    let e = require(x)?;
    let (n, d) = e.context().fraction_pub(&e, exact);
    Ok((Out(n), Out(d)))
}

/// `expand_log(e, deep, force, factor)`.
#[pyfunction]
pub(crate) fn _expand_log(
    py: Python<'_>,
    x: &Bound<'_, PyAny>,
    deep: bool,
    force: bool,
    factor: bool,
) -> PyResult<Out> {
    let e = require(x)?;
    py.detach(|| e.context().expand_log_full(&e, deep, force, factor))
        .map(Out)
        .map_err(err)
}

/// `expand_func(e, deep)`: the `func` hint of `expand`.
#[pyfunction]
pub(crate) fn expand_func(py: Python<'_>, x: &Bound<'_, PyAny>, deep: bool) -> PyResult<Out> {
    let e = require(x)?;
    py.detach(|| e.context().expand_func(&e, deep))
        .map(Out)
        .map_err(err)
}
