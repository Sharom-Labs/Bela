//! The groebnertools values as Python objects: polynomials are
//! `PolyElement`s, signatures `(monomial, index)`, labeled polynomials
//! `(signature, polynomial, number)` and critical pairs
//! `(Sign(um*f), um, f, Sign(vm*g), vm, g)`, as in SymPy.

use std::sync::Arc;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use bela_polys::rings::{PolyRing, SPoly};

use crate::polys::rings::{PyPolyElement, PyPolyRing, ring_obj};

pub type Obj<'py> = Bound<'py, PyAny>;

/// The ring of a `PolyRing` argument.
pub fn ring_in(ring: &Obj<'_>) -> PyResult<Arc<PolyRing>> {
    if let Ok(ring) = ring.cast::<PyPolyRing>() {
        return Ok(ring.get().ring.clone());
    }
    let value = crate::native::convert::retained_value(ring);
    crate::native::with_ctx(ring.py(), |c| {
        c.poly_ring(&value)?
            .map(|(ring, _)| ring)
            .ok_or_else(|| bela_core::Error::Type("expected a PolyRing".into()).into())
    })
}

/// A polynomial: a `PolyElement`, or (with the ring) anything it converts.
pub fn poly_in(p: &Obj<'_>, ring: Option<&Arc<PolyRing>>) -> PyResult<SPoly> {
    if let Ok(e) = p.cast::<PyPolyElement>() {
        return Ok(e.borrow().small()?.clone());
    }
    let value = crate::native::convert::retained_value(p);
    if let Some((bela_polys::domain::Dom::Poly(_), coefficient)) =
        crate::native::with_ctx(p.py(), |c| {
            bela_native::ops::slim_po3_boundary::source_element(c, &value)
        })?
    {
        return match coefficient {
            bela_polys::domain::Coef::Poly(poly) => Ok((*poly).clone()),
            _ => Err(pyo3::exceptions::PyNotImplementedError::new_err(
                "this polynomial operation requires machine-word exponents",
            )),
        };
    }
    match ring {
        Some(r) => ring_obj(p.py(), r)?.get().new_elem(p.py(), p),
        None => Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "expected a PolyElement, got {}",
            p.get_type().name()?
        ))),
    }
}

/// A list of polynomials, of the ring of the first (or `ring`).
pub fn polys_in(seq: &Obj<'_>, ring: Option<&Arc<PolyRing>>) -> PyResult<Vec<SPoly>> {
    let mut out: Vec<SPoly> = vec![];
    for p in seq.try_iter()? {
        let r = ring
            .cloned()
            .or_else(|| out.first().map(|q| q.ring.clone()));
        out.push(poly_in(&p?, r.as_ref())?);
    }
    Ok(out)
}

pub fn poly_out<'py>(py: Python<'py>, p: SPoly) -> PyResult<Obj<'py>> {
    let domain = bela_polys::domain::Dom::Poly(p.ring.clone());
    let coefficient = bela_polys::domain::Coef::Poly(Arc::new(p));
    crate::native::convert::to_py(py, bela_native::Value::element(&domain, coefficient), None)
}

pub fn polys_out<'py>(py: Python<'py>, ps: Vec<SPoly>) -> PyResult<Obj<'py>> {
    let items = ps
        .into_iter()
        .map(|p| poly_out(py, p))
        .collect::<PyResult<Vec<_>>>()?;
    items.into_bound_py_any(py)
}
