//! `DomainMatrix` arithmetic: the operators (which unify domains and
//! formats) and the methods (which don't).

use pyo3::prelude::*;
use pyo3::types::PyInt;
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::Rep;

use super::super::rep::{dm_class, dm_err, mat_dom, read_dm};
use super::super::scalar::DomainScalar;
use super::access::out;
use super::{Obj, R};
use crate::polys::domains::errors::poly_error;
use crate::polys::domains::ops;

fn is_dm(b: &Obj<'_>) -> PyResult<bool> {
    b.is_instance(dm_class(b.py())?.as_any())
}

fn ni<'py>(a: &Obj<'py>) -> R<'py> {
    Ok(a.py().NotImplemented().into_bound(a.py()))
}

/// The matrix and a scalar operand in a common domain.
fn with_scalar(a: &Obj<'_>, s: &DomainScalar) -> PyResult<(Rep, Coef)> {
    let py = a.py();
    let m = read_dm(a)?;
    let (ds, c) = (s.dom(py)?, s.coef(py)?);
    let k = m.dom().unify(&ds, None).map_err(poly_error)?;
    let m = m.convert_to(&k).map_err(dm_err)?;
    let c = k.convert_from(&c, &ds).map_err(poly_error)?;
    Ok((m, c))
}

#[pyfunction]
pub fn __mul__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if is_dm(b)? {
        return out(a, &read_dm(a)?.op(&read_dm(b)?, '*').map_err(dm_err)?);
    }
    let d = mat_dom(a)?;
    if ops::contains(&d, b)? {
        return scalarmul(a, b);
    }
    if let Ok(s) = b.cast::<DomainScalar>() {
        let (m, c) = with_scalar(a, s.get())?;
        return out(a, &m.scalarmul(&c, false));
    }
    ni(a)
}

#[pyfunction]
pub fn __rmul__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    let d = mat_dom(a)?;
    if ops::contains(&d, b)? {
        return rscalarmul(a, b);
    }
    if let Ok(s) = b.cast::<DomainScalar>() {
        let (m, c) = with_scalar(a, s.get())?;
        return out(a, &m.scalarmul(&c, true));
    }
    ni(a)
}

/// `A / lamda`.
#[pyfunction]
pub fn __truediv__<'py>(a: &Obj<'py>, lamda: &Obj<'py>) -> R<'py> {
    let py = a.py();
    let m = read_dm(a)?;
    let k = m.dom().clone();
    let (c, kl) =
        if lamda.is_instance_of::<PyInt>() && !lamda.is_instance_of::<pyo3::types::PyBool>() {
            (Coef::Int(lamda.extract()?), Dom::ZZ)
        } else if k.is_field() && ops::contains(&k, lamda)? {
            (
                crate::polys::domains::convert::convert(lamda, &k)?,
                k.clone(),
            )
        } else if let Ok(s) = lamda.cast::<DomainScalar>() {
            (s.get().coef(py)?, s.get().dom(py)?)
        } else {
            return ni(a);
        };
    let f = m.convert_to(&k.get_field()).map_err(dm_err)?;
    let kk = f.dom().unify(&kl, None).map_err(poly_error)?;
    let f = f.convert_to(&kk).map_err(dm_err)?;
    let l = kk.convert_from(&c, &kl).map_err(poly_error)?;
    if l.is_zero() {
        return Err(pyo3::exceptions::PyZeroDivisionError::new_err(""));
    }
    if kk.is_one(&l) {
        return out(a, &f);
    }
    if matches!(kk, Dom::Alg(_)) {
        return Err(anp_rtruediv());
    }
    let inv = kk.exquo(&kk.one(), &l).map_err(poly_error)?;
    out(a, &f.mul_scalar(&inv, false))
}

/// SymPy's `1 / a` for an `ANP` `a` (which has no `__rtruediv__`).
pub(crate) fn anp_rtruediv() -> PyErr {
    pyo3::exceptions::PyTypeError::new_err("unsupported operand type(s) for /: 'int' and 'ANP'")
}

fn scalarmul<'py>(a: &Obj<'py>, lamda: &Obj<'py>) -> R<'py> {
    let m = read_dm(a)?;
    let c = ops::elem(lamda, m.dom())?;
    out(a, &m.scalarmul(&c, false))
}

fn rscalarmul<'py>(a: &Obj<'py>, lamda: &Obj<'py>) -> R<'py> {
    let m = read_dm(a)?;
    let c = ops::elem(lamda, m.dom())?;
    out(a, &m.scalarmul(&c, true))
}

#[pyfunction]
pub fn __eq__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    let py = a.py();
    if !a.is_instance(&b.get_type())? {
        return ni(a);
    }
    let (domain, rep) = (pyo3::intern!(py, "domain"), pyo3::intern!(py, "rep"));
    let eq = a.getattr(domain)?.eq(b.getattr(domain)?)? && a.getattr(rep)?.eq(b.getattr(rep)?)?;
    Ok(pyo3::types::PyBool::new(py, eq).to_owned().into_any())
}
