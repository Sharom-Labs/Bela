//! Domain elements: Python objects as `bela-polys` coefficients (`K(a)`,
//! `K.convert(a)`) and back, through the domains' own conversions
//! (`polys::domains::convert`), the ring and field elements being this
//! crate's `PolyElement`s and `FracElement`s.
//!
//! An element of `GF(p)` or of an algebraic field doesn't carry its
//! domain, so turning one into a Python object needs it: `coef_out` takes
//! it, and the dense functions' results use the domain of the call
//! (`with_out_dom`).
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::cell::RefCell;
use std::sync::Arc;

use num_rational::BigRational;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt};
use bela_polys::domain::{Coef, Dom};
use bela_polys::fields::SFrac;
use bela_polys::rings::SPoly;

use crate::polys::domains::convert as dc;
use crate::polys::domains::elements::ModInt;
use crate::polys::domains::mpq::Mpq;
use crate::polys::fields::PyFracElement;
use crate::polys::rings::PyPolyElement;

thread_local! {
    /// The domains of the dense calls in progress, innermost last.
    static OUT_DOM: RefCell<Vec<Dom>> = const { RefCell::new(Vec::new()) };
}

/// The domain of a call's results while it lives.
pub struct OutDom;

impl Drop for OutDom {
    fn drop(&mut self) {
        OUT_DOM.with(|d| d.borrow_mut().pop());
    }
}

/// Make `k` the domain of the results until the guard drops.
pub fn with_out_dom(k: &Dom) -> OutDom {
    OUT_DOM.with(|d| d.borrow_mut().push(k.clone()));
    OutDom
}

/// The element of `K` a Python object stands for: `K.convert(a)`.
/// Raises `CoercionFailed` when `a` isn't (convertible to) an element.
pub fn convert_py(obj: &Bound<'_, PyAny>, k: &Dom) -> PyResult<Coef> {
    match ring_element(obj, k)? {
        Some(r) => r.ok_or_else(|| {
            let s = obj.repr().map(|s| s.to_string()).unwrap_or_default();
            crate::polys::errors::coercion(format!(
                "Cannot convert {s} of type {} to {}",
                dc::py_type(obj),
                k.name()
            ))
        }),
        None => dc::convert(obj, k),
    }
}

/// `K.convert(a)` of a `PolyElement` or `FracElement` (`Some(None)` when
/// it fails), `None` for other objects.
fn ring_element(obj: &Bound<'_, PyAny>, k: &Dom) -> PyResult<Option<Option<Coef>>> {
    if let Ok(p) = obj.cast::<PyPolyElement>() {
        let p = p.borrow().small()?.clone();
        let src = Dom::Poly(p.ring.clone());
        if &src == k {
            return Ok(Some(Some(Coef::Poly(Arc::new(p)))));
        }
        if p.is_ground() {
            // A constant polynomial: its coefficient, from the ground domain.
            let c = p.constant();
            if let Ok(a) = k.convert_from(&c, &p.ring.dom) {
                return Ok(Some(Some(a)));
            }
        }
        return Ok(Some(k.convert_from(&Coef::Poly(Arc::new(p)), &src).ok()));
    }
    if let Ok(f) = obj.cast::<PyFracElement>() {
        let f = f.get().frac(obj.py())?;
        let src = Dom::Frac(f.ring.clone());
        if &src == k {
            return Ok(Some(Some(Coef::Frac(Arc::new(f)))));
        }
        return Ok(Some(k.convert_from(&Coef::Frac(Arc::new(f)), &src).ok()));
    }
    Ok(None)
}

/// `K.convert(a)`, `None` when it fails.
pub fn convert_opt(obj: &Bound<'_, PyAny>, k: &Dom) -> PyResult<Option<Coef>> {
    if obj.is_instance_of::<PyBool>() {
        return Ok(None);
    }
    match ring_element(obj, k)? {
        Some(r) => Ok(r),
        None => Ok(dc::convert(obj, k).ok()),
    }
}

/// An element of `K` given as a Python object, for the dense functions:
/// `K.convert(a)`, with plain integers taken as they are.
pub fn coef_in(obj: &Bound<'_, PyAny>, k: &Dom) -> PyResult<Coef> {
    match k {
        Dom::ZZ => {
            if let Ok(n) = obj.cast::<PyInt>() {
                return Ok(Coef::Int(crate::core::bigint_from_py(n.as_any())?));
            }
        }
        Dom::QQ => {
            if let Ok(q) = obj.cast::<Mpq>() {
                return Ok(Coef::Rat(q.get().q.clone()));
            }
        }
        Dom::FF(f) => {
            if let Ok(m) = obj.cast::<ModInt>()
                && m.get().ff.p == f.p
            {
                return Ok(Coef::Mod(m.get().val.clone()));
            }
        }
        _ => {}
    }
    convert_py(obj, k)
}

/// The domain an element is of when nothing says otherwise.
fn natural_dom(c: &Coef) -> Option<Dom> {
    Some(match c {
        Coef::Int(_) => Dom::ZZ,
        Coef::Rat(_) => Dom::QQ,
        Coef::GInt(_) => Dom::ZZ_I,
        Coef::GRat(_) => Dom::QQ_I,
        Coef::Real(_, p) => Dom::RR(*p),
        Coef::Cplx(_, p) => Dom::CC(*p),
        Coef::Ex(_) => crate::ctx().domain_ex(),
        Coef::Poly(p) => Dom::Poly(p.ring.clone()),
        Coef::Frac(f) => Dom::Frac(f.ring.clone()),
        Coef::BigPoly(p) => Dom::Poly(p.ring.clone()),
        Coef::BigFrac(f) => Dom::Frac(f.ring.clone()),
        Coef::Mod(_) | Coef::Alg(_) | Coef::FinExt(_) | Coef::Quot(_) => return None,
    })
}

/// The Python object of an element of `k`.
pub fn coef_out<'py>(py: Python<'py>, c: &Coef, k: &Dom) -> PyResult<Bound<'py, PyAny>> {
    if let Dom::Agca(_) = k {
        return crate::polys::agca::elements::to_py(py, c, k);
    }
    Ok(match c {
        Coef::Poly(p) => Bound::new(py, PyPolyElement::new(SPoly::clone(p)))?.into_any(),
        Coef::Frac(f) => Bound::new(py, PyFracElement::new(py, SFrac::clone(f))?)?.into_any(),
        // an integer as `QQ`'s element is a `PythonMPQ`
        Coef::Int(n) if matches!(k, Dom::QQ) => {
            dc::to_py(py, &Coef::Rat(BigRational::from_integer(n.clone())), k)?
        }
        Coef::Int(_) | Coef::Rat(_) if !matches!(k, Dom::ZZ | Dom::QQ) => {
            dc::to_py(py, c, &natural_dom(c).expect("a number"))?
        }
        Coef::Mod(_) | Coef::Alg(_) | Coef::FinExt(_) | Coef::Quot(_) => dc::to_py(py, c, k)?,
        _ => dc::to_py(py, c, &natural_dom(c).expect("not modular"))?,
    })
}

/// The Python object of a result of a dense call: of the call's domain
/// (`with_out_dom`), else the element's own.
pub fn coef_out_ctx<'py>(py: Python<'py>, c: &Coef) -> PyResult<Bound<'py, PyAny>> {
    let k = OUT_DOM.with(|d| d.borrow().last().cloned());
    match (k, natural_dom(c)) {
        (Some(k), _) if matches!(c, Coef::Mod(_) | Coef::Alg(_) | Coef::FinExt(_)) => {
            coef_out(py, c, &k)
        }
        (_, Some(k)) => coef_out(py, c, &k),
        (Some(k), None) => coef_out(py, c, &k),
        (None, None) => Err(pyo3::exceptions::PyTypeError::new_err(
            "an element of a finite or algebraic field needs its domain",
        )),
    }
}
