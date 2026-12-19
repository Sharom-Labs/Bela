//! Polynomial and fraction-field elements retain their native sparse storage.

use pyo3::prelude::*;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};

use crate::polys::fields::PyFracElement;
use crate::polys::rings::{PyPolyElement, ring_obj};

pub(crate) fn to_py<'py>(py: Python<'py>, c: &Coef, dom: &Dom) -> PyResult<Bound<'py, PyAny>> {
    if bela_native::ops::slim_po3_boundary::active() {
        return crate::native::convert::to_py(
            py,
            bela_native::Value::element(dom, c.clone()),
            None,
        );
    }
    match c {
        Coef::Poly(_) | Coef::BigPoly(_) => {
            let value = PyPolyElement::from_coefficient(c.clone());
            ring_obj(py, value.value.ring())?;
            Ok(Bound::new(py, value)?.into_any())
        }
        Coef::Frac(_) | Coef::BigFrac(_) => {
            Ok(Bound::new(py, PyFracElement::from_coefficient(py, c)?)?.into_any())
        }
        _ => Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "not an element of {}",
            dom.name()
        ))),
    }
}

pub(crate) fn from_py(obj: &Bound<'_, PyAny>, dom: &Dom) -> PyResult<Option<Coef>> {
    if bela_native::ops::slim_po3_boundary::active() {
        let value = crate::native::convert::retained_value(obj);
        if let Some((source_domain, coefficient)) = crate::native::with_ctx(obj.py(), |c| {
            bela_native::ops::slim_po3_boundary::source_element(c, &value)
        })? {
            return Ok((source_domain == *dom).then_some(coefficient));
        }
    }
    match dom {
        Dom::Poly(r) => match obj.cast::<PyPolyElement>() {
            Ok(p) if p.borrow().value.ring() == r => Ok(Some(p.borrow().value.coefficient())),
            _ => Ok(None),
        },
        Dom::Frac(r) => match obj.cast::<PyFracElement>() {
            Ok(f) if f.get().ring(obj.py()) == *r => Ok(Some(f.get().coefficient(obj.py()))),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

pub(crate) fn of_type(obj: &Bound<'_, PyAny>, dom: &Dom) -> bool {
    parent(obj).is_some_and(|d| d == *dom)
}

pub(crate) fn parent(obj: &Bound<'_, PyAny>) -> Option<Dom> {
    if let Ok(p) = obj.cast::<PyPolyElement>() {
        return Some(Dom::Poly(p.borrow().value.ring().clone()));
    }
    if let Ok(f) = obj.cast::<PyFracElement>() {
        return Some(Dom::Frac(f.get().ring(obj.py())));
    }
    if bela_native::ops::slim_po3_boundary::active() {
        let value = crate::native::convert::retained_value(obj);
        return crate::native::with_ctx(obj.py(), |c| {
            bela_native::ops::slim_po3_boundary::source_element(c, &value)
        })
        .ok()
        .flatten()
        .map(|(domain, _)| domain);
    }
    None
}
