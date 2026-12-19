//! polys / numberfields adapter support.
use bela_polytools::prelude::MinpolyContext as _;
use bela_polytools::prelude::MinpolySurdsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::*;

pub(crate) fn minpoly_dom(
    symbols: &[Bound<'_, PyAny>],
) -> PyResult<bela_polytools::minpoly::MinpolyDomain> {
    Ok(bela_polytools::minpoly::MinpolyDomain {
        symbols: require_all(symbols)?,
    })
}

/// `_choose_factor(factors, x, v, dom)`: the index of the factor.
#[pyfunction]
pub(crate) fn _minpoly_choose_factor(
    py: Python<'_>,
    factors: Vec<Bound<'_, PyAny>>,
    x: &Bound<'_, PyAny>,
    v: &Bound<'_, PyAny>,
    symbols: Vec<Bound<'_, PyAny>>,
) -> PyResult<usize> {
    let (fs, x, v) = (require_all(&factors)?, require(x)?, require(v)?);
    let dom = minpoly_dom(&symbols)?;
    py.detach(|| x.context().minpoly_choose_factor(&fs, &x, &v, &dom))
        .map_err(err)
}

/// `_separate_sq(p)`.
#[pyfunction]
pub(crate) fn _minpoly_separate_sq(py: Python<'_>, p: &Bound<'_, PyAny>) -> PyResult<Out> {
    let p = require(p)?;
    py.detach(|| p.context().mp_separate_sq(&p))
        .map(Out)
        .map_err(err)
}

/// `_minpoly_op_algebraic_element(Add or Mul, ex1, ex2, x, dom, mp1, mp2)`.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
pub(crate) fn _minpoly_op(
    py: Python<'_>,
    add: bool,
    ex1: &Bound<'_, PyAny>,
    ex2: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    symbols: Vec<Bound<'_, PyAny>>,
    mp1: Option<&Bound<'_, PyAny>>,
    mp2: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let (ex1, ex2, x) = (require(ex1)?, require(ex2)?, require(x)?);
    let (mp1, mp2) = (mp1.map(require).transpose()?, mp2.map(require).transpose()?);
    let dom = minpoly_dom(&symbols)?;
    py.detach(|| {
        x.context()
            .minpoly_op_algebraic_element(add, &ex1, &ex2, &x, &dom, mp1, mp2)
    })
    .map(Out)
    .map_err(err)
}

/// `_minpoly_groebner(ex, x, cls)`.
#[pyfunction]
pub(crate) fn _minpoly_groebner(
    py: Python<'_>,
    ex: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let (ex, x) = (require(ex)?, require(x)?);
    py.detach(|| x.context().minpoly_groebner(&ex, &x))
        .map(Out)
        .map_err(err)
}
