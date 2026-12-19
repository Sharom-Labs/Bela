//! `ANP` (`sympy/polys/polyclasses.py`): an element of an algebraic field,
//! a polynomial over `QQ` reduced modulo the field's minimal polynomial.

use std::sync::Arc;

use num_rational::BigRational;
use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use bela_polys::anp::AlgDom;
use bela_polys::domain::{Coef, Dom};

use super::super::convert;
use super::super::errors::poly_error;
use super::super::mpq::Mpq;

/// An algebraic number: `rep` modulo `modulus`, both highest degree first.
#[pyclass(frozen, name = "ANP", module = "sympy_bela.polys.polyclasses")]
pub struct Anp {
    pub(crate) rep: Vec<BigRational>,
    pub(crate) field: Arc<AlgDom>,
}

/// The Python element of an algebraic field.
pub fn alg_element<'py>(
    py: Python<'py>,
    a: &[BigRational],
    k: &Arc<AlgDom>,
) -> PyResult<Bound<'py, PyAny>> {
    Ok(Bound::new(
        py,
        Anp {
            rep: a.to_vec(),
            field: k.clone(),
        },
    )?
    .into_any())
}

/// The representation of `obj` if it is an element of `k`.
/// A standalone `ANP` (`ANP(rep, mod, QQ)`) with the field's modulus is
/// one too.
pub fn alg_rep(obj: &Bound<'_, PyAny>, k: &AlgDom) -> Option<Vec<BigRational>> {
    if let Ok(a) = obj.cast::<Anp>() {
        let a = a.get();
        return (a.field.modulus == k.modulus).then(|| a.rep.clone());
    }
    let (rep, modulus) = crate::polys::polyclasses::anp::qq_parts(obj)?;
    (modulus == k.modulus).then_some(rep)
}

/// The field of an `ANP`.
pub fn alg_parent(obj: &Bound<'_, PyAny>) -> Option<Dom> {
    obj.cast::<Anp>()
        .ok()
        .map(|a| Dom::Alg(a.get().field.clone()))
}

fn mpqs<'py>(py: Python<'py>, v: &[BigRational]) -> PyResult<Vec<Bound<'py, PyAny>>> {
    v.iter()
        .map(|q| Ok(Bound::new(py, Mpq::new(q.clone()))?.into_any()))
        .collect()
}

fn mpq_repr(v: &[BigRational]) -> String {
    let items: Vec<String> = v
        .iter()
        .map(|q| format!("MPQ({},{})", q.numer(), q.denom()))
        .collect();
    format!("[{}]", items.join(", "))
}

impl Anp {
    fn dom(&self) -> Dom {
        Dom::Alg(self.field.clone())
    }

    fn coef(&self) -> Coef {
        Coef::Alg(Arc::new(self.rep.clone()))
    }

    fn of_coef(&self, py: Python<'_>, c: &Coef) -> PyResult<Py<PyAny>> {
        Ok(convert::to_py(py, c, &self.dom())?.unbind())
    }

    fn other(&self, o: &Bound<'_, PyAny>) -> Option<Coef> {
        convert::convert(o, &self.dom()).ok()
    }

    fn binop(
        &self,
        other: &Bound<'_, PyAny>,
        f: impl FnOnce(&Dom, &Coef, &Coef) -> PyResult<Coef>,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        match self.other(other) {
            Some(o) => {
                let d = self.dom();
                let r = f(&d, &self.coef(), &o)?;
                self.of_coef(py, &r)
            }
            None => Ok(py.NotImplemented()),
        }
    }
}

#[pymethods]
impl Anp {
    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(slf.as_any(), name, None))
    }

    #[getter]
    fn rep<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        mpqs(py, &self.rep)
    }

    #[getter]
    fn r#mod<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        mpqs(py, &self.field.modulus)
    }

    #[getter]
    fn dom_<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        super::super::wrap_dom(py, Dom::QQ)
    }

    fn to_list<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        mpqs(py, &self.rep)
    }

    fn mod_to_list<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        mpqs(py, &self.field.modulus)
    }

    #[allow(non_snake_case)]
    fn LC(&self) -> Mpq {
        Mpq::new(self.rep.first().cloned().unwrap_or_default())
    }

    #[allow(non_snake_case)]
    fn TC(&self) -> Mpq {
        Mpq::new(self.rep.last().cloned().unwrap_or_default())
    }

    #[getter]
    fn is_ground(&self) -> bool {
        self.rep.len() <= 1
    }

    #[getter]
    fn is_zero(&self) -> bool {
        self.rep.is_empty()
    }

    #[getter]
    fn is_one(&self) -> bool {
        self.rep.len() == 1 && self.rep[0] == BigRational::from_integer(1.into())
    }

    fn __repr__(&self) -> String {
        format!(
            "ANP({}, {}, QQ)",
            mpq_repr(&self.rep),
            mpq_repr(&self.field.modulus)
        )
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        let r = pyo3::types::PyTuple::new(py, mpqs(py, &self.rep)?)?;
        let m = pyo3::types::PyTuple::new(py, mpqs(py, &self.field.modulus)?)?;
        ("ANP", r, m).into_pyobject(py)?.hash()
    }

    fn __bool__(&self) -> bool {
        !self.rep.is_empty()
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Some(o) = self.other(other) else {
            return Ok(py.NotImplemented());
        };
        let Coef::Alg(o) = o else { unreachable!() };
        let r = match op {
            CompareOp::Eq => self.rep == *o,
            CompareOp::Ne => self.rep != *o,
            CompareOp::Lt => self.rep < *o,
            CompareOp::Le => self.rep <= *o,
            CompareOp::Gt => self.rep > *o,
            CompareOp::Ge => self.rep >= *o,
        };
        Ok(pyo3::types::PyBool::new(py, r)
            .to_owned()
            .into_any()
            .unbind())
    }

    fn __pos__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.of_coef(py, &self.dom().neg(&self.coef()))
    }

    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.add(a, b)))
    }

    fn __radd__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.add(b, a)))
    }

    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.sub(a, b)))
    }

    fn __rsub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.sub(b, a)))
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.mul(a, b)))
    }

    fn __rmul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |d, a, b| Ok(d.mul(b, a)))
    }

    /// `quo` by another `ANP` (a zero one is `NotInvertible`), otherwise
    /// `quo_ground`, whose `dup_quo_ground` rejects a zero ground divisor.
    fn __truediv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let ground = !other.is_instance_of::<Anp>();
        self.binop(other, |d, a, b| {
            if ground && b.is_zero() {
                return Err(pyo3::exceptions::PyZeroDivisionError::new_err(
                    "polynomial division",
                ));
            }
            d.exquo(a, b).map_err(poly_error)
        })
    }

    // SymPy's `ANP` has no `__rtruediv__`: `1 / a` is a TypeError.

    fn __pow__(&self, py: Python<'_>, n: i64, _modulo: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let d = self.dom();
        let mut base = self.coef();
        if n < 0 {
            base = d.exquo(&d.one(), &base).map_err(poly_error)?;
        }
        self.of_coef(py, &d.pow(&base, n.unsigned_abs() as usize))
    }
}
