//! Bindings for `bela_solvers::bivariate`, used by
//! `python/sympy_bela/solvers/bivariate.py`.
use bela_solvers::prelude::BivariateApiContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use pyo3::prelude::*;

use super::super::{Out, ctx, err, exprs, require};
use super::outs;

/// `_filtered_gens(poly, symbol)` for the generators of `poly`.
#[pyfunction]
fn _filtered_gens(
    py: Python<'_>,
    gens: &Bound<'_, PyAny>,
    symbol: &Bound<'_, PyAny>,
) -> PyResult<Vec<Out>> {
    let (g, s) = (exprs(gens)?, require(symbol)?);
    let c = ctx();
    py.detach(|| c.filtered_gens_pub(&g, &s))
        .map(outs)
        .map_err(err)
}

/// `_lambert(eq, x)`.
#[pyfunction]
fn _lambert(py: Python<'_>, eq: &Bound<'_, PyAny>, x: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let (eq, x) = (require(eq)?, require(x)?);
    let c = ctx();
    py.detach(|| c.lambert_pub(&eq, &x)).map(outs).map_err(err)
}

/// `_solve_lambert(f, symbol, gens)`.
#[pyfunction]
fn _solve_lambert(
    py: Python<'_>,
    f: &Bound<'_, PyAny>,
    symbol: &Bound<'_, PyAny>,
    gens: &Bound<'_, PyAny>,
) -> PyResult<Vec<Out>> {
    let (f, s, g) = (require(f)?, require(symbol)?, exprs(gens)?);
    let c = ctx();
    py.detach(|| c.solve_lambert_pub(&f, &s, &g))
        .map(outs)
        .map_err(err)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_filtered_gens, m)?)?;
    m.add_function(wrap_pyfunction!(_lambert, m)?)?;
    m.add_function(wrap_pyfunction!(_solve_lambert, m)?)?;
    Ok(())
}
