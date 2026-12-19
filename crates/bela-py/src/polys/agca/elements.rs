//! The elements of the old rings in Python: a global ring's are `DMP`s,
//! a local ring's and the old fraction field's `DMF`s, a quotient ring's
//! `QuotientRingElement`s.
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyTuple};
use bela_polys::agca::{AgcaRing, Module};
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom, PResult};
use bela_polys::fields::SFrac;
use bela_polys::rings::SPoly;

use crate::ctx;
use crate::polys::conv::convert_py;
use crate::polys::domains::wrap_dom;
use crate::polys::errors::perr;
use crate::polys::polyclasses::{PyDMP, dmf};

type Obj<'py> = Bound<'py, PyAny>;

/// The ring of a `Dom::Agca`.
pub(crate) fn ring_of(d: &Dom) -> PyResult<&AgcaRing> {
    d.agca()
        .ok_or_else(|| PyTypeError::new_err(format!("{} is not an old polynomial ring", d.name())))
}

/// `str(expr)` of a ring element.
pub(crate) fn elem_str(c: &Coef, d: &Dom) -> String {
    bela_core::display::to_str(&ctx().domain_to_sympy(c, d))
}

/// `repr(I)` of an ideal: `<g1,g2,...>`.
pub(crate) fn ideal_str(i: &Module) -> String {
    let gens: Vec<String> = i.gens().iter().map(|g| elem_str(&g[0], &i.ring)).collect();
    format!("<{}>", gens.join(","))
}

/// A quotient ring's element (`QuotientRingElement`).
#[pyclass(
    frozen,
    name = "QuotientRingElement",
    module = "sympy_bela._sympy_bela.polys.agca"
)]
pub struct QuotientRingElement {
    pub ring: Dom,
    /// Its `Coef::Quot`.
    pub elem: Coef,
}

impl QuotientRingElement {
    fn r(&self) -> &AgcaRing {
        self.ring.agca().expect("a quotient ring")
    }

    fn wrap<'py>(&self, py: Python<'py>, c: PResult<Coef>) -> PyResult<Obj<'py>> {
        let c = c.map_err(perr)?;
        Ok(Bound::new(
            py,
            QuotientRingElement {
                ring: self.ring.clone(),
                elem: c,
            },
        )?
        .into_any())
    }

    /// `self.ring.convert(o)`, `None` when it fails (`NotImplemented`).
    fn other(&self, o: &Obj<'_>) -> Option<Coef> {
        if let Ok(q) = o.cast::<QuotientRingElement>() {
            if q.get().ring == self.ring {
                return Some(q.get().elem.clone());
            }
        }
        convert_py(o, &self.ring).ok()
    }
}

#[pymethods]
impl QuotientRingElement {
    #[getter]
    fn ring<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        wrap_dom(py, self.ring.clone())
    }

    #[getter]
    fn data<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        let AgcaRing::Quot(q) = self.r() else {
            unreachable!()
        };
        to_py(py, AgcaRing::quot_data(&self.elem), &q.base)
    }

    fn __str__(&self) -> String {
        let AgcaRing::Quot(q) = self.r() else {
            unreachable!()
        };
        format!(
            "{} + {}",
            elem_str(AgcaRing::quot_data(&self.elem), &q.base),
            ideal_str(&q.ideal)
        )
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }

    fn __bool__(&self) -> PyResult<bool> {
        Ok(!self.r().is_zero(&self.elem).map_err(perr)?)
    }

    fn __add__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        match self.other(o) {
            Some(b) => self.wrap(py, self.r().add(&self.elem, &b)),
            None => Ok(py.NotImplemented().into_bound(py)),
        }
    }

    fn __radd__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.__add__(py, o)
    }

    fn __neg__<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        self.wrap(py, self.r().neg(&self.elem))
    }

    fn __sub__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        match self.other(o) {
            Some(b) => self.wrap(py, self.r().sub(&self.elem, &b)),
            None => Ok(py.NotImplemented().into_bound(py)),
        }
    }

    fn __rsub__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        match self.other(o) {
            Some(b) => self.wrap(py, self.r().sub(&b, &self.elem)),
            None => Ok(py.NotImplemented().into_bound(py)),
        }
    }

    fn __mul__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        match self.other(o) {
            Some(b) => self.wrap(py, self.r().mul(&self.elem, &b)),
            None => Ok(py.NotImplemented().into_bound(py)),
        }
    }

    fn __rmul__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.__mul__(py, o)
    }

    fn __truediv__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        match self.other(o) {
            Some(b) => self.wrap(py, self.r().truediv(&self.elem, &b)),
            None => Ok(py.NotImplemented().into_bound(py)),
        }
    }

    fn __rtruediv__<'py>(&self, py: Python<'py>, o: &Obj<'py>) -> PyResult<Obj<'py>> {
        // `self.ring.revert(self)*o`.
        let r = self.r();
        let inv = r.revert(&self.elem).map_err(perr)?;
        match self.other(o) {
            Some(b) => self.wrap(py, r.mul(&inv, &b)),
            None => Ok(py.NotImplemented().into_bound(py)),
        }
    }

    fn __pow__<'py>(&self, py: Python<'py>, n: i64, _m: Option<&Obj<'py>>) -> PyResult<Obj<'py>> {
        let r = self.r();
        if n < 0 {
            let inv = r.revert(&self.elem).map_err(perr)?;
            return self.wrap(py, r.pow(&inv, n.unsigned_abs() as usize));
        }
        self.wrap(py, r.pow(&self.elem, n as usize))
    }

    fn __eq__(&self, o: &Obj<'_>) -> PyResult<bool> {
        let Ok(q) = o.cast::<QuotientRingElement>() else {
            return Ok(false);
        };
        if q.get().ring != self.ring {
            return Ok(false);
        }
        self.r().eq(&self.elem, &q.get().elem).map_err(perr)
    }

    fn __ne__(&self, o: &Obj<'_>) -> PyResult<bool> {
        Ok(!self.__eq__(o)?)
    }
}

/// The level of an old ring's elements.
fn lev(r: &AgcaRing) -> usize {
    r.old().map_or(0, |o| o.ngens() - 1)
}

/// The dense numerator and denominator of a fraction.
fn dense_frac(f: &SFrac) -> (Dmp, Dmp) {
    (f.numer.to_dense(), f.denom.to_dense())
}

/// The Python object of an element of an old ring.
pub(crate) fn to_py<'py>(py: Python<'py>, c: &Coef, dom: &Dom) -> PyResult<Obj<'py>> {
    let r = ring_of(dom)?;
    match (r, c) {
        (AgcaRing::Global(o), Coef::Poly(p)) => {
            Ok(Bound::new(py, PyDMP::new(p.to_dense(), lev(r), o.dom.clone()))?.into_any())
        }
        (AgcaRing::Local(o) | AgcaRing::Frac(o), Coef::Frac(f)) => {
            let (n, d) = dense_frac(f);
            dmf::to_py(py, n, d, lev(r), o.dom.clone())
        }
        (AgcaRing::Quot(_), Coef::Quot(_)) => Ok(Bound::new(
            py,
            QuotientRingElement {
                ring: dom.clone(),
                elem: c.clone(),
            },
        )?
        .into_any()),
        _ => Err(PyTypeError::new_err(format!(
            "not an element of {}",
            dom.name()
        ))),
    }
}

/// The element of `dom` a Python object of its type is (no conversion).
pub(crate) fn try_from_py(obj: &Obj<'_>, dom: &Dom) -> PyResult<Option<Coef>> {
    let r = ring_of(dom)?;
    if obj.is_instance_of::<PyInt>() && !obj.is_instance_of::<pyo3::types::PyBool>() {
        let n = crate::core::bigint_from_py(obj)?;
        return Ok(Some(dom.from_int(n)));
    }
    match r {
        AgcaRing::Global(o) => {
            if let Ok(p) = obj.cast::<PyDMP>() {
                let p = p.get();
                if p.lev == lev(r) && p.dom == o.dom {
                    return Ok(Some(Coef::Poly(Arc::new(SPoly::from_dense(
                        &o.ring, &p.rep,
                    )))));
                }
            }
        }
        AgcaRing::Local(o) | AgcaRing::Frac(o) => {
            if let Some((n, d, l, k)) = dmf::parts(obj)? {
                if l == lev(r) && k == o.dom {
                    let f = SFrac::new(
                        SPoly::from_dense(&o.ring, &n),
                        SPoly::from_dense(&o.ring, &d),
                    )
                    .map_err(perr)?;
                    return Ok(Some(match r {
                        AgcaRing::Local(_) => r.local_new(o, f).map_err(perr)?,
                        _ => Coef::Frac(Arc::new(f)),
                    }));
                }
            }
        }
        AgcaRing::Quot(_) => {
            if let Ok(q) = obj.cast::<QuotientRingElement>() {
                if q.get().ring == *dom {
                    return Ok(Some(q.get().elem.clone()));
                }
            }
        }
    }
    Ok(None)
}

/// `K.of_type(a)`.
pub(crate) fn of_type(obj: &Obj<'_>, dom: &Dom) -> bool {
    let Ok(r) = ring_of(dom) else { return false };
    match r {
        AgcaRing::Global(_) => obj.is_instance_of::<PyDMP>(),
        AgcaRing::Local(_) | AgcaRing::Frac(_) => dmf::class(obj.py())
            .and_then(|c| obj.is_instance(&c))
            .unwrap_or(false),
        AgcaRing::Quot(_) => obj
            .cast::<QuotientRingElement>()
            .is_ok_and(|q| q.get().ring == *dom),
    }
}

/// The ring a `QuotientRingElement` belongs to.
pub(crate) fn parent(obj: &Obj<'_>) -> Option<Dom> {
    obj.cast::<QuotientRingElement>()
        .ok()
        .map(|q| q.get().ring.clone())
}

/// `K.dtype`.
pub(crate) fn dtype<'py>(py: Python<'py>, dom: &Dom) -> PyResult<Obj<'py>> {
    Ok(match ring_of(dom)? {
        AgcaRing::Global(_) => py.get_type::<PyDMP>().into_any(),
        AgcaRing::Local(_) | AgcaRing::Frac(_) => dmf::class(py)?,
        AgcaRing::Quot(_) => py.get_type::<QuotientRingElement>().into_any(),
    })
}

/// A polynomial of the ring from a dict of monomials or a nested list.
fn poly_arg(a: &Obj<'_>, o: &bela_polys::agca::OldRing) -> PyResult<Option<SPoly>> {
    let u = o.ngens() - 1;
    if let Ok(d) = a.cast::<PyDict>() {
        let mut terms = vec![];
        for (m, c) in d.iter() {
            let m: Vec<usize> = match m.extract::<usize>() {
                Ok(i) => vec![i],
                Err(_) => m.extract()?,
            };
            terms.push((m, convert_py(&c, &o.dom)?));
        }
        return Ok(Some(SPoly::from_terms(&o.ring, terms)));
    }
    if a.is_instance_of::<PyList>() {
        let p = PyDMP::from_py(a, u, o.dom.clone())?;
        return Ok(Some(SPoly::from_dense(&o.ring, &p.rep)));
    }
    if let Ok(p) = a.cast::<PyDMP>() {
        let p = p.get().convert_to(&o.dom);
        return Ok(Some(SPoly::from_dense(&o.ring, &p.rep)));
    }
    Ok(None)
}

/// `K(a)` (`K.new(a)`): from a dict, nested list, `DMP`, a `(num, den)`
/// pair for the fractions, or an element of the ground domain.
pub(crate) fn call<'py>(py: Python<'py>, dom: &Dom, a: &Obj<'py>) -> PyResult<Obj<'py>> {
    let r = ring_of(dom)?;
    let c = match r {
        AgcaRing::Global(o) => match poly_arg(a, o)? {
            Some(p) => Coef::Poly(Arc::new(p)),
            None => convert_py(a, dom)?,
        },
        AgcaRing::Local(o) | AgcaRing::Frac(o) => {
            let f = if let Ok(t) = a.cast::<PyTuple>() {
                let n = poly_arg(&t.get_item(0)?, o)?;
                let d = poly_arg(&t.get_item(1)?, o)?;
                match (n, d) {
                    (Some(n), Some(d)) => Some(SFrac::new(n, d).map_err(perr)?),
                    _ => None,
                }
            } else {
                poly_arg(a, o)?
                    .map(|p| SFrac::from_poly(p).map_err(perr))
                    .transpose()?
            };
            match f {
                Some(f) => match r {
                    AgcaRing::Local(_) => r.local_new(o, f).map_err(perr)?,
                    _ => Coef::Frac(Arc::new(f)),
                },
                None => convert_py(a, dom)?,
            }
        }
        AgcaRing::Quot(_) => convert_py(a, dom)?,
    };
    to_py(py, &c, dom)
}
