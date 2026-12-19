//! `DomainScalar` (`sympy/polys/matrices/domainscalar.py`): an element with
//! its domain.

use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use pyo3::types::PyInt;
use bela_polys::domain::{Coef, Dom};

use crate::native::convert::retained_value;
use crate::polys::domains::convert::{from_py, to_py};
use crate::polys::domains::errors::poly_error;
use crate::polys::domains::{dom_of, wrap_dom};

#[pyclass(
    frozen,
    name = "DomainScalar",
    module = "sympy_bela.polys.matrices.domainscalar"
)]
pub struct DomainScalar {
    pub(crate) element: Py<PyAny>,
    pub(crate) domain: Py<PyAny>,
}

impl DomainScalar {
    pub(crate) fn make<'py>(
        py: Python<'py>,
        c: &Coef,
        d: &Dom,
        dobj: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, DomainScalar>> {
        let dobj = match dobj {
            Some(o) => o.clone(),
            None => wrap_dom(py, d.clone())?,
        };
        Bound::new(
            py,
            DomainScalar {
                element: to_py(py, c, d)?.unbind(),
                domain: dobj.unbind(),
            },
        )
    }

    pub(crate) fn dom(&self, py: Python<'_>) -> PyResult<Dom> {
        dom_of(self.domain.bind(py))
    }

    pub(crate) fn coef(&self, py: Python<'_>) -> PyResult<Coef> {
        from_py(self.element.bind(py), &self.dom(py)?)
    }

    /// `self.unify(other)`: both in the unified domain.
    fn unify2(&self, py: Python<'_>, o: &DomainScalar) -> PyResult<(Coef, Coef, Dom)> {
        let (d1, d2) = (self.dom(py)?, o.dom(py)?);
        let k = d1.unify(&d2, None).map_err(poly_error)?;
        let a = k.convert_from(&self.coef(py)?, &d1).map_err(poly_error)?;
        let b = k.convert_from(&o.coef(py)?, &d2).map_err(poly_error)?;
        Ok((a, b, k))
    }

    fn binop<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        f: impl FnOnce(&Dom, &Coef, &Coef) -> PyResult<Coef>,
        ints: bool,
    ) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let o = match other.cast::<DomainScalar>() {
            Ok(o) => o.clone(),
            Err(_) if ints && other.is_instance_of::<PyInt>() => {
                let zz = wrap_dom(py, Dom::ZZ)?;
                Bound::new(
                    py,
                    DomainScalar {
                        element: other.clone().unbind(),
                        domain: zz.unbind(),
                    },
                )?
            }
            Err(_) => return Ok(py.NotImplemented()),
        };
        let (a, b, k) = self.unify2(py, o.get())?;
        let r = f(&k, &a, &b)?;
        Ok(Self::make(py, &r, &k, None)?.into_any().unbind())
    }
}

#[pymethods]
impl DomainScalar {
    #[new]
    fn py_new(element: &Bound<'_, PyAny>, domain: &Bound<'_, PyAny>) -> PyResult<Self> {
        crate::native::with_ctx(element.py(), |c| {
            bela_native::ops::slim_po4_domain_scalar::validate(
                c,
                &retained_value(element),
                &retained_value(domain),
            )
        })?;
        Ok(DomainScalar {
            element: element.clone().unbind(),
            domain: domain.clone().unbind(),
        })
    }

    #[getter]
    fn element(&self, py: Python<'_>) -> Py<PyAny> {
        self.element.clone_ref(py)
    }

    #[getter]
    fn domain(&self, py: Python<'_>) -> Py<PyAny> {
        self.domain.clone_ref(py)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(self.element.bind(py).repr()?.to_string())
    }

    fn __bool__(&self, py: Python<'_>) -> PyResult<bool> {
        self.element.bind(py).is_truthy()
    }

    fn __add__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |k, a, b| Ok(k.add(a, b)), false)
    }

    fn __sub__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |k, a, b| Ok(k.sub(a, b)), false)
    }

    fn __mul__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |k, a, b| Ok(k.mul(a, b)), true)
    }

    fn __floordiv__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |k, a, b| k.quo(a, b).map_err(poly_error), false)
    }

    fn __mod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.binop(other, |k, a, b| k.rem(a, b).map_err(poly_error), false)
    }

    fn __divmod__(&self, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Ok(o) = other.cast::<DomainScalar>() else {
            return Ok(py.NotImplemented());
        };
        let (a, b, k) = self.unify2(py, o.get())?;
        let (q, r) = k.div(&a, &b).map_err(poly_error)?;
        Ok(
            (Self::make(py, &q, &k, None)?, Self::make(py, &r, &k, None)?)
                .into_pyobject(py)?
                .into_any()
                .unbind(),
        )
    }

    fn __pow__(
        &self,
        py: Python<'_>,
        n: &Bound<'_, PyAny>,
        _m: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        if !n.is_instance_of::<PyInt>() {
            return Ok(py.NotImplemented());
        }
        let e = self.element.bind(py).pow(n, py.None())?;
        Ok(Bound::new(
            py,
            DomainScalar {
                element: e.unbind(),
                domain: self.domain.clone_ref(py),
            },
        )?
        .into_any()
        .unbind())
    }

    fn __pos__(&self, py: Python<'_>) -> PyResult<Self> {
        Ok(DomainScalar {
            element: self.element.bind(py).pos()?.unbind(),
            domain: self.domain.clone_ref(py),
        })
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<Self> {
        Ok(DomainScalar {
            element: self.element.bind(py).neg()?.unbind(),
            domain: self.domain.clone_ref(py),
        })
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let Ok(o) = other.cast::<DomainScalar>() else {
            return Ok(py.NotImplemented());
        };
        let o = o.get();
        let eq = self.element.bind(py).eq(o.element.bind(py))?
            && self.domain.bind(py).eq(o.domain.bind(py))?;
        match op {
            CompareOp::Eq => Ok(pyo3::types::PyBool::new(py, eq)
                .to_owned()
                .into_any()
                .unbind()),
            CompareOp::Ne => Ok(pyo3::types::PyBool::new(py, !eq)
                .to_owned()
                .into_any()
                .unbind()),
            _ => Ok(py.NotImplemented()),
        }
    }
}
