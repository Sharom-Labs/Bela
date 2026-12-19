//! `ring.from_dense(f)`. (SymPy's `IPolys` methods, the dense functions
//! as methods of a ring, are the shared table's:
//! `bela_native::ops::polys::compat`, installed on `PolyRing` by
//! `sympy_bela.polys.compatibility`.)

use pyo3::prelude::*;
use bela_polys::rings::SPoly;

use super::element::elem;
use super::ring::PyPolyRing;
use crate::polys::conv::dmp_in;

/// `ring.from_dense(f)`.
pub fn from_dense<'py>(
    r: &Bound<'py, PyPolyRing>,
    f: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let rr = r.get();
    let u = rr.ring.ngens().saturating_sub(1);
    let d = dmp_in(f, u, &rr.ring.dom)?;
    Ok(Bound::new(r.py(), elem(SPoly::from_dense(&rr.ring, &d)))?.into_any())
}
