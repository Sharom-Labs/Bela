//! Internal Risch exception and polynomial argument conversion.

use pyo3::prelude::*;
use bela_polytools::poly::Poly;

use crate::PyPoly;

pyo3::create_exception!(
    _sympy_bela,
    NonElementaryIntegralException,
    pyo3::exceptions::PyException,
    "SymPy's `NonElementaryIntegralException`."
);

/// A `PolyRep` argument.
pub(crate) fn poly(obj: &Bound<'_, PyAny>) -> PyResult<Poly> {
    Ok(obj.cast::<PyPoly>()?.get().inner.clone())
}
