//! `to_rational_coeffs` and `_torational_factor_list` of
//! `sympy.polys.polytools` (the root methods of `Poly` are table
//! operations: `bela_native`).
use bela_polytools::prelude::TorationalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use pyo3::prelude::*;

use crate::{Out, PyPoly, ctx, err, pp, require};

/// `to_rational_coeffs(f)`: `(lc, alpha, None, g)`, `(None, None, beta,
/// g)` or `None`.
#[pyfunction]
fn _poly_to_rational_coeffs<'py>(
    py: Python<'py>,
    f: &PyPoly,
) -> PyResult<Option<Bound<'py, pyo3::types::PyTuple>>> {
    use bela_polytools::torational::ToRational;
    let r = ctx().poly_to_rational_coeffs(&f.inner).map_err(err)?;
    let none = || py.None().into_bound(py);
    let out = |e| Out(e).into_pyobject(py).map(Bound::into_any);
    Ok(match r {
        None => None,
        Some(ToRational::Rescale(lc, a, g)) => Some(pyo3::types::PyTuple::new(
            py,
            [out(lc)?, out(a)?, none(), Bound::new(py, pp(g))?.into_any()],
        )?),
        Some(ToRational::Translate(b, g)) => Some(pyo3::types::PyTuple::new(
            py,
            [none(), none(), out(b)?, Bound::new(py, pp(g))?.into_any()],
        )?),
    })
}

/// `_torational_factor_list(p, x)`.
#[pyfunction]
fn _torational_factor_list<'py>(
    py: Python<'py>,
    p: &Bound<'py, PyAny>,
    x: &Bound<'py, PyAny>,
) -> PyResult<Option<crate::FactorList<'py>>> {
    let (p, x) = (require(p)?, require(x)?);
    match py.detach(|| ctx().torational_factor_list(&p, &x)) {
        Ok(None) => Ok(None),
        Ok(Some(r)) => crate::factor_list_out(py, Ok(r)).map(Some),
        Err(e) => Err(err(e)),
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_poly_to_rational_coeffs, m)?)?;
    m.add_function(wrap_pyfunction!(_torational_factor_list, m)?)?;
    Ok(())
}
