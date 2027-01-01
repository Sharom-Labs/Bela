//! Bindings for `bela_integrals`, used by `python/sympy_bela/integrals/`.
#[allow(unused_imports)]
use bela_integrals::prelude::*;

use bela_integrals::IntegralHints;
use pyo3::prelude::*;

use super::{Out, ctx, err, require, take_callback_error};

pub(crate) mod de;
pub(crate) mod intpoly;
pub(crate) mod manual;
mod meijer;
mod quadrature;
mod risch;
mod transforms;
mod val;
pub(crate) use val::NonElementaryIntegralException;

/// Real constant-jump correction shared with definite integration.
#[pyfunction]
fn _add_atan_floor_terms(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let (e, x) = (require(e)?, require(x)?);
    let result = py.detach(|| ctx().atan_tan_continuity(&e, &x));
    take_callback_error()?;
    result.map(Out).map_err(err)
}

/// `Integral.doit(**hints)`.
#[pyfunction]
#[pyo3(signature = (e, deep=true, meijerg=None, risch=None, manual=None, heurisch=None, conds="piecewise", final_=true, integrals=true))]
#[allow(clippy::too_many_arguments)]
fn _integral_doit(
    py: Python<'_>,
    e: &Bound<'_, PyAny>,
    deep: bool,
    meijerg: Option<bool>,
    risch: Option<bool>,
    manual: Option<bool>,
    heurisch: Option<bool>,
    conds: &str,
    final_: bool,
    integrals: bool,
) -> PyResult<Py<PyAny>> {
    let e = require(e)?;
    let conds = bela_native::ops::slim_ca1_integrals::conds(conds).map_err(err)?;
    let hints = IntegralHints {
        deep,
        meijerg,
        risch,
        manual,
        heurisch,
        conds,
        final_,
        integrals,
    };
    bela_integrals::clear_stale_errors();
    let r = py
        .detach(|| bela_integrals::stated(ctx(), ctx().integral_doit(&e, &hints)?, &hints, false));
    take_callback_error()?;
    let r = r.map_err(err)?;
    crate::native::value_to_py(
        py,
        bela_native::ops::slim_ca1_integrals::separate(r, conds),
        None,
    )
    .map(Bound::unbind)
}

/// `IndexedIntegral._indexed_process_limits(limits)`: `(repl, limits)`,
/// `repl` a dict from each `Indexed` variable to its dummy.
#[pyfunction]
fn _indexed_process_limits<'py>(
    py: Python<'py>,
    limits: &Bound<'py, pyo3::types::PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::call(
        py,
        "slim_ca1_indexed_process_limits",
        &pyo3::types::PyTuple::new(py, [limits])?,
        None,
    )
    .map(|v| v.into_bound(py))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_add_atan_floor_terms, m)?)?;
    m.add_function(wrap_pyfunction!(_integral_doit, m)?)?;
    m.add_function(wrap_pyfunction!(_indexed_process_limits, m)?)?;
    meijer::register(m)?;
    manual::register(m)?;
    risch::register(m)?;
    transforms::register(m)?;
    crate::submodule::add(m, "quadrature", quadrature::register)?;
    Ok(())
}
