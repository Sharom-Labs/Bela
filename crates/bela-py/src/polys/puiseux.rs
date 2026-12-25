//! `sympy.polys.puiseux`: `PuiseuxRing` and `PuiseuxPoly` over
//! `bela_polys::puiseux`.

#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use bela_polys::domain::Dom;
use bela_polys::puiseux::{PuiseuxPoly, Q, QMonom};
use bela_polys::rings::PolyRing;
use num_rational::BigRational;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};

use crate::polys::conv::{coef_out, dom_to_py};
use crate::polys::domains::mpq::Mpq;
use crate::polys::rings::{PyPolyElement, PyPolyRing};
use bela_native::ops::slim_po3_puiseux as kernel;

type Obj<'py> = Bound<'py, PyAny>;

#[doc = bela_docs::sympy__polys__puiseux__PuiseuxRing!()]
#[pyclass(
    frozen,
    weakref,
    name = "PuiseuxRing",
    module = "sympy_bela._sympy_bela.polys.puiseux"
)]
pub struct PyPuiseuxRing {
    pub ring: Arc<PolyRing>,
    pub poly_ring: Py<PyPolyRing>,
}

/// A Puiseux polynomial (SymPy's `PuiseuxPoly`).
#[pyclass(
    frozen,
    name = "PuiseuxPoly",
    module = "sympy_bela._sympy_bela.polys.puiseux"
)]
pub struct PyPuiseuxPoly {
    pub p: PuiseuxPoly,
    pub ring: Py<PyPuiseuxRing>,
}

/// A rational exponent as `QQ`'s element.
fn q_out<'py>(py: Python<'py>, q: &Q) -> PyResult<Obj<'py>> {
    Bound::new(
        py,
        Mpq::new(BigRational::new((*q.numer()).into(), (*q.denom()).into())),
    )
    .map(Bound::into_any)
}

/// An exponent: an integer or a rational (`QQ`'s element, a SymPy
/// `Rational` or a Python `Fraction`).
pub fn q_in(o: &Obj<'_>) -> PyResult<Q> {
    let value = crate::native::convert::retained_value(o);
    crate::native::with_ctx(o.py(), |c| kernel::rational(c, &value))
}

pub(crate) fn monom_out<'py>(py: Python<'py>, m: &QMonom) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(
        py,
        m.iter()
            .map(|e| q_out(py, e))
            .collect::<PyResult<Vec<_>>>()?,
    )
}

fn monom_in(o: &Obj<'_>) -> PyResult<QMonom> {
    o.try_iter()?.map(|e| q_in(&e?)).collect()
}

impl PyPuiseuxRing {
    fn wrap(slf: &Bound<'_, PyPuiseuxRing>, p: PuiseuxPoly) -> PyPuiseuxPoly {
        PyPuiseuxPoly {
            p,
            ring: slf.clone().unbind(),
        }
    }

    fn poly_ring<'py>(&self, py: Python<'py>) -> &Bound<'py, PyPolyRing> {
        self.poly_ring.bind(py)
    }

    /// `R.from_dict(terms)`.
    fn dict_in(&self, py: Python<'_>, terms: &Bound<'_, PyDict>) -> PyResult<PuiseuxPoly> {
        let mut out = vec![];
        for (m, c) in terms.iter() {
            let m = monom_in(&m)?;
            if m.len() != self.ring.ngens() {
                return Err(PyValueError::new_err(format!("invalid monomial {m:?}")));
            }
            out.push((m, self.poly_ring(py).get().coef_from(&c, None)?));
        }
        Ok(PuiseuxPoly::from_terms(&self.ring, out))
    }

    /// `R(arg)` for a non-dict: `from_poly(poly_ring(arg))`.
    fn call_in(&self, py: Python<'_>, arg: &Obj<'_>) -> PyResult<PuiseuxPoly> {
        if let Ok(d) = arg.cast::<PyDict>() {
            return self.dict_in(py, d);
        }
        if let Ok(p) = arg.cast::<PyPuiseuxPoly>() {
            if p.get().p.ring == self.ring {
                return Ok(p.get().p.clone());
            }
        }
        let p = self.poly_ring(py).get().new_elem(py, arg)?;
        Ok(PuiseuxPoly::from_poly(&p))
    }
}

#[pymethods]
impl PyPuiseuxRing {
    #[new]
    fn new(py: Python<'_>, symbols: &Obj<'_>, domain: &Obj<'_>) -> PyResult<Self> {
        let values = vec![
            crate::native::to_value(symbols)?,
            crate::native::to_value(domain)?,
        ];
        let ring = crate::native::with_ctx(py, |ctx| {
            let op = &bela_native::ops::polys::puiseux::RING;
            let args = bela_native::bind(op, values, Vec::<(String, bela_native::Value)>::new())?;
            let __n16_source_120 = op.run(ctx, &args)?;
            let Some(ring) = bela_native_polys::models::transport::puiseux_ring(&__n16_source_120)
            else {
                unreachable!()
            };
            Ok(ring.clone())
        })?;
        let r = crate::polys::rings::ring_obj(py, &ring)?;
        Ok(PyPuiseuxRing {
            ring,
            poly_ring: r.unbind(),
        })
    }

    #[getter]
    fn get_poly_ring(&self, py: Python<'_>) -> Py<PyPolyRing> {
        self.poly_ring.clone_ref(py)
    }

    #[getter]
    fn domain<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        dom_to_py(py, &self.ring.dom)
    }

    #[getter]
    fn symbols<'py>(&self, py: Python<'py>) -> Bound<'py, PyTuple> {
        self.poly_ring(py).get().symbols.bind(py).clone()
    }

    #[getter]
    fn ngens(&self) -> usize {
        self.ring.ngens()
    }

    #[getter]
    fn gens(slf: &Bound<'_, Self>) -> PyResult<Py<PyTuple>> {
        let py = slf.py();
        let r = slf.get();
        let gs = (0..r.ring.ngens())
            .map(|i| Bound::new(py, Self::wrap(slf, PuiseuxPoly::generator(&r.ring, i))))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, gs)?.unbind())
    }

    #[getter]
    fn zero(slf: &Bound<'_, Self>) -> PyPuiseuxPoly {
        Self::wrap(slf, PuiseuxPoly::zero(&slf.get().ring))
    }

    #[getter]
    fn one(slf: &Bound<'_, Self>) -> PyPuiseuxPoly {
        Self::wrap(slf, PuiseuxPoly::one(&slf.get().ring))
    }

    #[getter]
    fn zero_monom<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, vec![0usize; self.ring.ngens()])
    }

    /// `R.monomial_mul(a, b)`.
    fn monomial_mul<'py>(
        &self,
        py: Python<'py>,
        a: &Obj<'py>,
        b: &Obj<'py>,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let items = a
            .try_iter()?
            .zip(b.try_iter()?)
            .map(|(x, y)| x?.add(y?))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, items)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!(
            "PuiseuxRing({}, {})",
            self.symbols(py).repr()?,
            self.domain(py)?.str()?
        ))
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        self.__repr__(py)
    }

    fn __eq__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        match other.cast::<PyPuiseuxRing>() {
            Ok(o) => Ok((o.get().ring.symbols == self.ring.symbols
                && o.get().ring.dom == self.ring.dom)
                .into_bound_py_any(py)?
                .unbind()),
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    fn __call__(slf: &Bound<'_, Self>, arg: &Obj<'_>) -> PyResult<PyPuiseuxPoly> {
        let p = slf.get().call_in(slf.py(), arg)?;
        Ok(Self::wrap(slf, p))
    }
}

impl PyPuiseuxPoly {
    fn like(&self, py: Python<'_>, p: PuiseuxPoly) -> Self {
        PyPuiseuxPoly {
            p,
            ring: self.ring.clone_ref(py),
        }
    }

    fn dom(&self) -> &Dom {
        &self.p.ring.dom
    }

    /// The ground element of an `int` or of an element of the domain
    /// (`domain.of_type(other)`); `None` for anything else.
    fn binary(&self, other: &Obj<'_>, op: kernel::Binary, reverse: bool) -> PyResult<Py<PyAny>> {
        let value = crate::native::convert::retained_value(other);
        let p = crate::native::with_ctx(other.py(), |c| {
            kernel::binary(c, &self.p, &value, op, reverse)
        })?;
        self.result(other.py(), p)
    }

    /// The other operand: a Puiseux polynomial of the same ring
    /// (`ValueError` for another ring) or a ground element.

    fn result(&self, py: Python<'_>, p: Option<PuiseuxPoly>) -> PyResult<Py<PyAny>> {
        match p {
            Some(p) => Ok(Bound::new(py, self.like(py, p))?.into_any().unbind()),
            None => Ok(py.NotImplemented()),
        }
    }

    fn eq(&self, other: &Obj<'_>) -> PyResult<Option<bool>> {
        let value = crate::native::convert::retained_value(other);
        crate::native::with_ctx(other.py(), |c| kernel::equal(c, &self.p, &value))
    }

    fn format_terms(&self, py: Python<'_>) -> PyResult<String> {
        crate::native::with_ctx(py, |c| kernel::format(c, &self.p))
    }
}

#[pymethods]
impl PyPuiseuxPoly {
    /// `PuiseuxPoly(poly, ring)`.
    #[new]
    fn new(poly: &Bound<'_, PyPolyElement>, ring: &Bound<'_, PyPuiseuxRing>) -> PyResult<Self> {
        Ok(PyPuiseuxPoly {
            p: PuiseuxPoly::from_poly(&*poly.borrow().small()?),
            ring: ring.clone().unbind(),
        })
    }

    #[getter]
    fn ring(&self, py: Python<'_>) -> Py<PyPuiseuxRing> {
        self.ring.clone_ref(py)
    }

    #[getter]
    fn poly(&self) -> PyPolyElement {
        PyPolyElement::new(self.p.sympy_parts().0)
    }

    #[getter]
    fn monom<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.p
            .sympy_parts()
            .1
            .map(|m| PyTuple::new(py, m))
            .transpose()
    }

    #[getter]
    fn ns<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.p
            .sympy_parts()
            .2
            .map(|m| PyTuple::new(py, m))
            .transpose()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        PyList::new(
            py,
            self.p
                .ordered_terms()
                .iter()
                .map(|(m, _)| monom_out(py, m))
                .collect::<PyResult<Vec<_>>>()?,
        )?
        .try_iter()
        .map(Bound::into_any)
    }

    fn __getitem__<'py>(&self, py: Python<'py>, monom: &Obj<'py>) -> PyResult<Obj<'py>> {
        let m = monom_in(monom)?;
        match self.p.terms.get(&m) {
            Some(c) => coef_out(py, c, self.dom()),
            None => Err(PyKeyError::new_err(monom.clone().unbind())),
        }
    }

    fn __len__(&self) -> usize {
        self.p.len()
    }

    #[getter]
    fn is_term(&self) -> bool {
        self.p.is_term()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.format_terms(py)
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        self.format_terms(py)
    }

    fn __richcmp__(&self, other: &Obj<'_>, op: pyo3::basic::CompareOp) -> PyResult<Py<PyAny>> {
        use pyo3::basic::CompareOp as C;
        let py = other.py();
        match (op, self.eq(other)?) {
            (C::Eq, Some(b)) => Ok(b.into_bound_py_any(py)?.unbind()),
            (C::Ne, Some(b)) => Ok((!b).into_bound_py_any(py)?.unbind()),
            _ => Ok(py.NotImplemented()),
        }
    }

    fn __pos__(slf: Py<Self>) -> Py<Self> {
        slf
    }

    fn __neg__(&self, py: Python<'_>) -> Self {
        self.like(py, self.p.neg())
    }

    fn __add__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Add, false)
    }

    fn __radd__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Add, true)
    }

    fn __sub__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Subtract, false)
    }

    fn __rsub__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Subtract, true)
    }

    fn __mul__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Multiply, false)
    }

    fn __rmul__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Multiply, true)
    }

    fn __truediv__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Divide, false)
    }

    fn __rtruediv__(&self, other: &Obj<'_>) -> PyResult<Py<PyAny>> {
        self.binary(other, kernel::Binary::Divide, true)
    }

    fn __pow__(&self, other: &Obj<'_>, modulo: Option<&Obj<'_>>) -> PyResult<Py<PyAny>> {
        use crate::native::convert::retained_value;
        let exponent = retained_value(other);
        let modulus = modulo.map_or(bela_native::Value::None, retained_value);
        let p = crate::native::with_ctx(other.py(), |c| {
            kernel::power(c, &self.p, &exponent, &modulus)
        })?;
        self.result(other.py(), p)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyPuiseuxRing>()?;
    m.add_class::<PyPuiseuxPoly>()?;

    Ok(())
}
