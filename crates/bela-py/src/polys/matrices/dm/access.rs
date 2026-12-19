//! A `DomainMatrix`'s elements, formats and conversions.

use pyo3::prelude::*;
use pyo3::types::PySlice;
use bela_polys::matrices::Rep;

use super::super::rep::{dm_from_rep, dm_obj, mat_dom};
use super::super::scalar::DomainScalar;
use super::{Obj, R};
use crate::polys::domains::convert;

fn rep<'py>(a: &Obj<'py>) -> R<'py> {
    a.getattr("rep")
}

/// `A[i, j]`: a `DomainScalar`, or a submatrix for slices.
#[pyfunction]
pub fn __getitem__<'py>(a: &Obj<'py>, key: &Obj<'py>) -> R<'py> {
    let py = a.py();
    let (i, j): (Obj<'py>, Obj<'py>) = key.extract()?;
    let (m, n): (i64, i64) = a.getattr("shape")?.extract()?;
    let (isl, jsl) = (i.is_instance_of::<PySlice>(), j.is_instance_of::<PySlice>());
    if !isl && !jsl {
        let e = rep(a)?.call_method1("getitem", (i, j))?;
        return Ok(Bound::new(
            py,
            DomainScalar {
                element: e.unbind(),
                domain: a.getattr("domain")?.unbind(),
            },
        )?
        .into_any());
    }
    let to_slice = |x: &Obj<'py>, size: i64, what: &str| -> PyResult<Obj<'py>> {
        if x.is_instance_of::<PySlice>() {
            return Ok(x.clone());
        }
        let v: i64 = x.extract()?;
        if !(-size <= v && v < size) {
            return Err(pyo3::exceptions::PyIndexError::new_err(format!(
                "{what} index out of range"
            )));
        }
        let v = v.rem_euclid(size.max(1));
        Ok(PySlice::new(py, v as isize, (v + 1) as isize, 1).into_any())
    };
    let i = to_slice(&i, m, "Row")?;
    let j = to_slice(&j, n, "Column")?;
    dm_from_rep(&rep(a)?.call_method1("extract_slice", (i, j))?)
}

#[pyfunction]
pub fn __setitem__(a: &Obj<'_>, key: &Obj<'_>, value: &Obj<'_>) -> PyResult<()> {
    let (i, j): (Obj<'_>, Obj<'_>) = key.extract()?;
    if !convert::of_type(value, &mat_dom(a)?) {
        return Err(pyo3::exceptions::PyTypeError::new_err(""));
    }
    if i.is_instance_of::<pyo3::types::PyInt>() && j.is_instance_of::<pyo3::types::PyInt>() {
        rep(a)?.call_method1("setitem", (i, j, value))?;
        Ok(())
    } else {
        Err(pyo3::exceptions::PyNotImplementedError::new_err(""))
    }
}

#[pyfunction]
pub fn to_dfm<'py>(a: &Obj<'py>) -> R<'py> {
    rep(a)?.call_method0("to_dfm")
}

#[pyfunction]
pub fn is_zero_matrix<'py>(a: &Obj<'py>) -> R<'py> {
    rep(a)?.call_method0("is_zero_matrix")
}

#[pyfunction]
pub fn is_upper<'py>(a: &Obj<'py>) -> R<'py> {
    rep(a)?.call_method0("is_upper")
}

#[pyfunction]
pub fn is_lower<'py>(a: &Obj<'py>) -> R<'py> {
    rep(a)?.call_method0("is_lower")
}

#[pyfunction]
pub fn is_diagonal<'py>(a: &Obj<'py>) -> R<'py> {
    rep(a)?.call_method0("is_diagonal")
}

#[pyfunction]
pub fn is_square(a: &Obj<'_>) -> PyResult<bool> {
    let (m, n): (usize, usize) = a.getattr("shape")?.extract()?;
    Ok(m == n)
}

/// A new `DomainMatrix` of a computed value, keeping `a`'s domain object.
pub(crate) fn out<'py>(a: &Obj<'py>, r: &Rep) -> R<'py> {
    dm_obj(a.py(), r, Some(a))
}
