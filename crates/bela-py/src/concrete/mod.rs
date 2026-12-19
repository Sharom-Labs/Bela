//! Bindings for `Sum`, `Product` and Gosper's algorithm. The extension
//! module `sympy_bela._sympy_bela.concrete` holds what `python/sympy_bela/concrete` binds
//! to its classes (`limits`, `sums`).

use pyo3::prelude::*;
use pyo3::types::PyType;
use bela_core::Compound;

use super::{Out, ctx, err, exprs, require, take_callback_error};

mod delta;
mod limits;
mod sums;

pub(crate) fn kind_of(name: &str) -> PyResult<Compound> {
    bela_native::ops::slim_t1_limits::kind_of(name)
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
}

/// Resolve the semantic constructor by registered base identity, not by
/// the runtime subclass's spelling.
pub(crate) fn limits_kind(cls: &Bound<'_, PyType>) -> PyResult<Option<(Compound, bool)>> {
    for base in cls.mro().iter() {
        let name = base.cast::<PyType>()?.name()?;
        let name = name.to_str()?;
        if let Ok(kind) = bela_native::ops::slim_t1_limits::kind_of(name)
            && crate::wrappers::registered_class(cls.py(), name).is_some_and(|t| t.is(&base))
        {
            return Ok(Some((kind, base.is(cls))));
        }
    }
    Ok(None)
}

/// `has_finite_limits`, `has_reversed_limits` or `has_empty_sequence`.
#[pyfunction]
fn _limits_property(e: &Bound<'_, PyAny>, name: &str) -> PyResult<Option<bool>> {
    let e = require(e)?;
    bela_concrete::slim_ca1::limits_property(&e, name).map_err(err)
}

/// `hyperexpand(hyper(ap, bq, z))` (for testing).
#[pyfunction]
fn _hyperexpand(
    py: Python<'_>,
    ap: &Bound<'_, PyAny>,
    bq: &Bound<'_, PyAny>,
    z: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let (ap, bq, z) = (exprs(ap)?, exprs(bq)?, require(z)?);
    let r = py.detach(|| ctx().hyperexpand_hyper(&ap, &bq, &z));
    take_callback_error()?;
    r.map(Out).map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(m, "concrete", |s| {
        delta::register(s)?;
        limits::register(s)?;
        sums::register(s)
    })?;
    m.add_function(wrap_pyfunction!(_hyperexpand, m)?)?;
    m.add_function(wrap_pyfunction!(_limits_property, m)?)?;
    Ok(())
}
