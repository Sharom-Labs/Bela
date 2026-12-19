//! polys / functions adapter support.
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyGcdContext as _;
use bela_polytools::prelude::PolyRationalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::*;

pub(crate) type FactorList<'py> = (Out, Vec<(Out, Bound<'py, PyAny>)>);

/// A multiplicity: a Python `int`, or an expression, as SymPy returns it.
pub(crate) fn mult_out<'py>(
    py: Python<'py>,
    k: bela_polytools::poly::Mult,
) -> PyResult<Bound<'py, PyAny>> {
    match k {
        bela_polytools::poly::Mult::Py(k) => Ok(k.into_pyobject(py)?.into_any()),
        bela_polytools::poly::Mult::Ex(e) => Ok(Out(e).into_pyobject(py)?.into_any()),
    }
}

pub(crate) fn factor_list_out<'py>(
    py: Python<'py>,
    r: Result<(Expr, Vec<(Expr, bela_polytools::poly::Mult)>), Error>,
) -> PyResult<FactorList<'py>> {
    let (c, fs) = r.map_err(err)?;
    let fs = fs
        .into_iter()
        .map(|(f, k)| Ok((Out(f), mult_out(py, k)?)))
        .collect::<PyResult<_>>()?;
    Ok((Out(c), fs))
}

/// `gcd(f, g)` of polynomials.
#[pyfunction]
#[pyo3(signature = (f, g, *gens))]
pub(crate) fn gcd(
    py: Python<'_>,
    f: &Bound<'_, PyAny>,
    g: &Bound<'_, PyAny>,
    gens: Vec<Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let (f, g, gens) = (require(f)?, require(g)?, require_all(&gens)?);
    py.detach(|| f.context().poly_gcd(&f, &g, &gens))
        .map(Out)
        .map_err(err)
}

/// `lcm(f, g)` of polynomials.
#[pyfunction]
#[pyo3(signature = (f, g, *gens))]
pub(crate) fn lcm(
    py: Python<'_>,
    f: &Bound<'_, PyAny>,
    g: &Bound<'_, PyAny>,
    gens: Vec<Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let (f, g, gens) = (require(f)?, require(g)?, require_all(&gens)?);
    py.detach(|| f.context().poly_lcm(&f, &g, &gens))
        .map(Out)
        .map_err(err)
}

/// `cancel(f)`: a rational function in lowest terms.
#[pyfunction]
#[pyo3(signature = (x, *gens))]
pub(crate) fn cancel(
    py: Python<'_>,
    x: &Bound<'_, PyAny>,
    gens: Vec<Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let (e, gens) = (require(x)?, require_all(&gens)?);
    py.detach(|| e.context().cancel(&e, &gens))
        .map(Out)
        .map_err(err)
}

/// The generators `parallel_poly_from_expr` picks (for tests).
#[pyfunction]
pub(crate) fn _poly_gens(xs: Vec<Bound<'_, PyAny>>) -> PyResult<Vec<Out>> {
    let es = xs
        .iter()
        .map(|x| require(x))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(ctx().poly_gens(&es).into_iter().map(Out).collect())
}

/// `together(f)`: combine over a common denominator.
#[pyfunction]
#[pyo3(signature = (x, deep=false, fraction=true))]
pub(crate) fn together(
    py: Python<'_>,
    x: &Bound<'_, PyAny>,
    deep: bool,
    fraction: bool,
) -> PyResult<Out> {
    let e = require(x)?;
    py.detach(|| e.context().together_opts(&e, deep, fraction))
        .map(Out)
        .map_err(err)
}
