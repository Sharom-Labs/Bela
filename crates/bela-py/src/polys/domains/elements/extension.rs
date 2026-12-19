//! `ExtensionElement` (`sympy/polys/agca/extensions.py`): the elements of a
//! `MonogenicFiniteExtension`, remainders modulo its modulus.
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use pyo3::exceptions::{PyNotImplementedError, PyTypeError, PyValueError, PyZeroDivisionError};
use pyo3::prelude::*;
use pyo3::types::PyInt;
use bela_polys::domain::{Coef, Dom, PolyError};
use bela_polys::finext::{ExtRep, FinExtDom};

use super::super::convert;
use super::super::errors::poly_error;

/// An element of a finite extension: its representation and extension.
#[pyclass(
    frozen,
    name = "ExtensionElement",
    module = "sympy_bela.polys.agca.extensions"
)]
pub struct ExtElem {
    pub(crate) rep: ExtRep,
    pub(crate) ext: Arc<FinExtDom>,
    owner: Py<PyAny>,
}

fn rep_of(c: Coef) -> ExtRep {
    match c {
        Coef::FinExt(r) => r.to_vec(),
        _ => unreachable!("an extension element"),
    }
}

impl ExtElem {
    pub(crate) fn wrap(
        py: Python<'_>,
        rep: ExtRep,
        ext: Arc<FinExtDom>,
    ) -> PyResult<Bound<'_, PyAny>> {
        let owner = super::super::wrap_dom(py, Dom::FinExt(ext.clone()))?.unbind();
        Ok(Bound::new(py, ExtElem { rep, ext, owner })?.into_any())
    }

    fn dom(&self) -> Dom {
        Dom::FinExt(self.ext.clone())
    }

    fn new(&self, py: Python<'_>, c: Coef) -> PyResult<Py<PyAny>> {
        Ok(Bound::new(
            py,
            ExtElem {
                rep: rep_of(c),
                ext: self.ext.clone(),
                owner: self.owner.clone_ref(py),
            },
        )?
        .into_any()
        .unbind())
    }

    /// `f._get_rep(g)`: the representation of another element of the
    /// extension or of what it converts; `None` otherwise.
    fn get_rep(&self, g: &Bound<'_, PyAny>) -> Option<ExtRep> {
        if let Ok(e) = g.cast::<ExtElem>() {
            let e = e.get();
            return (e.ext == self.ext).then(|| e.rep.clone());
        }
        convert::convert(g, &self.dom()).ok().map(rep_of)
    }

    fn binop(
        &self,
        g: &Bound<'_, PyAny>,
        f: impl FnOnce(&FinExtDom, &[Coef]) -> PyResult<Coef>,
    ) -> PyResult<Py<PyAny>> {
        let py = g.py();
        match self.get_rep(g) {
            Some(r) => {
                let c = f(&self.ext, &r)?;
                self.new(py, c)
            }
            None => Ok(py.NotImplemented()),
        }
    }

    /// The error of `_divcheck`/`inverse`: `NotInvertible` (or, in a
    /// division, `ZeroDivisionError`) and `NotImplementedError`.
    fn div_error(&self, e: PolyError, what: &str, g: &[Coef]) -> PyErr {
        match e {
            PolyError::NotInvertible => PyZeroDivisionError::new_err(format!(
                "{} {what} {}",
                self.show(&self.rep),
                self.show(g)
            )),
            PolyError::NotImplemented(m) => PyNotImplementedError::new_err(format!(
                "Can not invert {} in {}. {m}",
                self.show(g),
                self.ext.name()
            )),
            e => poly_error(e),
        }
    }

    fn show(&self, rep: &[Coef]) -> String {
        let e = crate::ctx().domain_to_sympy(&bela_polys::finext::ext(rep.to_vec()), &self.dom());
        bela_core::display::to_str(&e)
    }
}

#[pymethods]
impl ExtElem {
    /// `f.rep`: the element of `K.ring`.
    #[getter]
    fn rep<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        // SymPy's `rep` is the dense `DMP` of the ring `K.ring`.
        let dmp = crate::polys::polyclasses::PyDMP::new(
            bela_polys::densebasic::Dmp::L(self.rep.clone()),
            0,
            self.ext.dom.clone(),
        );
        Ok(Bound::new(py, dmp)?.into_any())
    }

    #[getter]
    fn ext<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(self.owner.bind(py).clone())
    }

    fn __neg__(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.new(py, self.ext.neg(&self.rep))
    }

    fn __add__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let a = self.rep.clone();
        self.binop(g, |e, r| Ok(e.add(&a, r)))
    }

    fn __radd__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.__add__(g)
    }

    fn __sub__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let a = self.rep.clone();
        self.binop(g, |e, r| Ok(e.sub(&a, r)))
    }

    fn __rsub__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let a = self.rep.clone();
        self.binop(g, |e, r| Ok(e.sub(r, &a)))
    }

    fn __mul__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let a = self.rep.clone();
        self.binop(g, |e, r| Ok(e.mul(&a, r)))
    }

    fn __rmul__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.__mul__(g)
    }

    /// `f.inverse()`.
    fn inverse(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.ext.inverse(&self.rep) {
            Ok(c) => self.new(py, c),
            Err(PolyError::NotInvertible) => Err(poly_error(PolyError::NotInvertible)),
            Err(e) => Err(self.div_error(e, "/", &self.rep)),
        }
    }

    fn __truediv__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = g.py();
        let Some(r) = self.get_rep(g) else {
            return Ok(py.NotImplemented());
        };
        let inv = self
            .ext
            .inverse(&r)
            .map_err(|e| self.div_error(e, "/", &r))?;
        let Coef::FinExt(ir) = inv else {
            unreachable!()
        };
        self.new(py, self.ext.mul(&self.rep, &ir))
    }

    fn __floordiv__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.__truediv__(g)
    }

    fn __rtruediv__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = g.py();
        match convert::convert(g, &self.dom()) {
            Ok(c) => {
                let gr = rep_of(c);
                let inv = self
                    .ext
                    .inverse(&self.rep)
                    .map_err(|e| self.div_error_from(e, &gr))?;
                let Coef::FinExt(ir) = inv else {
                    unreachable!()
                };
                self.new(py, self.ext.mul(&gr, &ir))
            }
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    fn __rfloordiv__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        self.__rtruediv__(g)
    }

    fn __mod__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = g.py();
        let Some(r) = self.get_rep(g) else {
            return Ok(py.NotImplemented());
        };
        self.ext
            .divcheck(&r)
            .map_err(|e| self.div_error(e, "%", &r))?;
        self.new(py, self.ext.zero())
    }

    fn __rmod__(&self, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let py = g.py();
        match convert::convert(g, &self.dom()) {
            Ok(c) => {
                let gr = rep_of(c);
                self.ext
                    .divcheck(&self.rep)
                    .map_err(|e| self.div_error_from(e, &gr))?;
                self.new(py, self.ext.zero())
            }
            Err(_) => Ok(py.NotImplemented()),
        }
    }

    fn __pow__(&self, n: &Bound<'_, PyAny>, _m: Option<&Bound<'_, PyAny>>) -> PyResult<Py<PyAny>> {
        let py = n.py();
        if !n.is_instance_of::<PyInt>() {
            return Err(PyTypeError::new_err("exponent of type 'int' expected"));
        }
        let n: i64 = n.extract()?;
        let (base, n) = if n < 0 {
            match self.ext.inverse(&self.rep) {
                Ok(Coef::FinExt(r)) => (r.to_vec(), n.unsigned_abs() as usize),
                Ok(_) => unreachable!(),
                Err(PolyError::NotImplemented(_)) => {
                    return Err(PyValueError::new_err("negative powers are not defined"));
                }
                Err(e) => return Err(poly_error(e)),
            }
        } else {
            (self.rep.clone(), n as usize)
        };
        self.new(py, self.ext.pow(&base, n))
    }

    fn __hash__(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.rep.len().hash(&mut h);
        format!("{:?}", self.rep).hash(&mut h);
        self.ext.hash(&mut h);
        h.finish() >> 2
    }

    #[getter]
    fn is_ground(&self) -> bool {
        self.rep.len() <= 1
    }
}

impl ExtElem {
    /// The error of `g / f` (or `g % f`) for this `f`.
    fn div_error_from(&self, e: PolyError, g: &[Coef]) -> PyErr {
        match e {
            PolyError::NotInvertible => {
                PyZeroDivisionError::new_err(format!("{} / {}", self.show(g), self.show(&self.rep)))
            }
            e => self.div_error(e, "/", &self.rep),
        }
    }
}
