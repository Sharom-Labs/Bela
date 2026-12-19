//! Retained intrinsic polynomial views and their binding protocols.
//! Public mathematical operations are installed from the shared native table.

use pyo3::exceptions::{PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{Monom, SPoly};

use super::ring::{PyPolyRing, ring_obj};
use crate::polys::conv::{Py2, Tup, coef_out, convert_py};
use pyo3::IntoPyObjectExt;

type ElementViews = std::collections::HashMap<
    usize,
    (
        bela_native::shared::WeakObject,
        Py<pyo3::types::PyWeakrefReference>,
    ),
>;
static ELEMENT_VIEWS: std::sync::Mutex<Option<ElementViews>> = std::sync::Mutex::new(None);
pub(crate) fn remember_element(object: &Bound<'_, PyPolyElement>) -> PyResult<()> {
    let owner = object.borrow().value.owner.object();
    let reference = pyo3::types::PyWeakrefReference::new(object)?.unbind();
    let mut discarded = vec![];
    {
        let mut guard = ELEMENT_VIEWS.lock().unwrap();
        let views = guard.get_or_insert_with(Default::default);
        if views.len() >= 128 && views.len() % 64 == 0 {
            let stale = views
                .iter()
                .filter(|(_, (owner, _))| !owner.is_alive())
                .map(|(key, _)| *key)
                .collect::<Vec<_>>();
            for key in stale {
                if let Some(entry) = views.remove(&key) {
                    discarded.push(entry);
                }
            }
        }
        if let Some(old) = views.insert(owner.identity(), (owner.downgrade(), reference)) {
            discarded.push(old);
        }
    }
    drop(discarded);
    Ok(())
}
pub(crate) fn owned_element<'py>(
    py: Python<'py>,
    owner: bela_native::shared::Shared<bela_native::ops::polys::element_state::Owner>,
) -> PyResult<Bound<'py, PyPolyElement>> {
    use pyo3::types::PyWeakrefMethods;
    let reference = ELEMENT_VIEWS.lock().unwrap().as_ref().and_then(|m| {
        m.get(&owner.object().identity())
            .map(|(_, r)| r.clone_ref(py))
    });
    if let Some(object) = reference.and_then(|r| r.bind(py).upgrade()) {
        return object.cast_into().map_err(Into::into);
    }
    let object = Bound::new(py, PyPolyElement::from_owner(py, owner)?)?;
    remember_element(&object)?;
    Ok(object)
}
/// A polynomial of a `PolyRing` (SymPy's `PolyElement`).
#[pyclass(weakref, name = "PolyElement", module = "sympy_bela._sympy_bela.polys.rings")]
pub struct PyPolyElement {
    pub _parent_view: Option<Py<PyPolyRing>>,
    pub value: super::value::PolyValue,
}

impl PyPolyElement {
    // Copy-protocol bridge; public copy() is installed from the operation table.

    pub fn small(&self) -> PyResult<super::value::Small> {
        self.value.small()
    }
    pub fn small_mut(&mut self) -> PyResult<super::value::SmallMut<'_>> {
        self.value.small_mut()
    }
    pub fn from_owner(
        py: Python<'_>,
        owner: bela_native::shared::Shared<bela_native::ops::polys::element_state::Owner>,
    ) -> PyResult<Self> {
        let value = super::value::PolyValue::from_owner(owner);
        let parent_view = ring_obj(py, value.ring())?.unbind();
        Ok(Self {
            _parent_view: Some(parent_view),
            value,
        })
    }
    pub fn from_coefficient(value: Coef) -> Self {
        let value = super::value::PolyValue::from_coefficient(value);
        let parent_view =
            crate::host_attach(|py| ring_obj(py, value.ring()).ok().map(Bound::unbind));
        Self {
            _parent_view: parent_view,
            value,
        }
    }

    fn lookup(&self, m: &Bound<'_, PyAny>) -> Option<Coef> {
        match self.value.snapshot() {
            super::value::PolyData::Small(p) => {
                p.terms.get(&m.extract::<Vec<usize>>().ok()?).cloned()
            }
            super::value::PolyData::Wide(p) => p
                .terms
                .get(&m.extract::<Vec<num_bigint::BigInt>>().ok()?)
                .cloned(),
        }
    }
    pub fn new(p: SPoly) -> Self {
        let parent_view = crate::host_attach(|py| ring_obj(py, &p.ring).ok().map(Bound::unbind));
        PyPolyElement {
            _parent_view: parent_view,
            value: super::value::PolyValue::Small(p),
        }
    }
}

/// A new element.
pub fn elem(p: SPoly) -> PyPolyElement {
    PyPolyElement::new(p)
}

fn ring_of<'py>(py: Python<'py>, p: &SPoly) -> PyResult<Bound<'py, PyPolyRing>> {
    ring_obj(py, &p.ring)
}

fn terms_py<'py>(py: Python<'py>, t: Vec<(Monom, Coef)>) -> PyResult<Bound<'py, PyList>> {
    let items = t
        .into_iter()
        .map(|(m, c)| (Tup(m), c).py(py))
        .collect::<PyResult<Vec<_>>>()?;
    PyList::new(py, items)
}

impl PyPolyElement {
    fn k(&self) -> &Dom {
        &self.value.ring().dom
    }

    fn coef(&self, a: &Bound<'_, PyAny>) -> PyResult<Coef> {
        convert_py(a, self.k())
    }
}

#[pymethods]
impl PyPolyElement {
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        if let Some(parent) = &self._parent_view {
            visit.call(parent)?;
        }
        Ok(())
    }
    fn __clear__(&mut self) {
        self._parent_view = None;
    }
    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(slf.as_any(), name, None))
    }

    #[new]
    fn py_new(
        py: Python<'_>,
        ring: &Bound<'_, PyPolyRing>,
        init: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let r = ring.get();
        if init.cast::<PyDict>().is_ok() {
            return r.from_dict_any(init, None);
        }
        let d = py.import("builtins")?.getattr("dict")?.call1((init,))?;
        r.from_dict_any(&d, None)
    }

    #[getter]
    fn ring<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyPolyRing>> {
        ring_obj(py, self.value.ring())
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        let me = slf.borrow();
        let terms = terms_py(py, me.small()?.ordered_terms())?;
        let d = py.import("builtins")?.getattr("dict")?.call1((terms,))?;
        (slf.get_type(), (ring_of(py, &*me.small()?)?, d)).into_bound_py_any(py)
    }

    fn __richcmp__(
        &self,
        other: &Bound<'_, PyAny>,
        op: pyo3::basic::CompareOp,
    ) -> PyResult<Py<PyAny>> {
        use pyo3::basic::CompareOp as C;
        let py = other.py();
        match op {
            C::Eq => Ok(self.eq(other)?.into_bound_py_any(py)?.unbind()),
            C::Ne => Ok((!self.eq(other)?).into_bound_py_any(py)?.unbind()),
            _ => Ok(py.NotImplemented()),
        }
    }

    fn drop(slf: &Bound<'_, Self>, r#gen: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), r#gen.clone()])?;
        crate::native::call(slf.py(), "PolyElement.drop", &args, None)
    }

    fn drop_to_ground(slf: &Bound<'_, Self>, r#gen: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), r#gen.clone()])?;
        crate::native::call(slf.py(), "PolyElement.drop_to_ground", &args, None)
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        match self.value.snapshot() {
            super::value::PolyData::Small(p) => super::printing::poly_str(py, &p),
            super::value::PolyData::Wide(p) => super::printing::wide_poly_str(py, &p),
        }
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.__str__(py)
    }

    // -- the mapping ------------------------------------------------------------

    fn __len__(&self) -> usize {
        match self.value.snapshot() {
            super::value::PolyData::Small(p) => p.terms.len(),
            super::value::PolyData::Wide(p) => p.terms.len(),
        }
    }

    fn __bool__(&self) -> bool {
        !self.value.is_zero()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.keys(py)?.try_iter().map(|i| i.into_any())
    }

    fn __contains__(&self, m: &Bound<'_, PyAny>) -> bool {
        self.lookup(m).is_some()
    }

    fn __getitem__<'py>(
        &self,
        py: Python<'py>,
        m: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match self.lookup(m) {
            Some(c) => coef_out(py, &c, &self.value.ring().dom),
            None => Err(PyKeyError::new_err(m.clone().unbind())),
        }
    }

    fn __setitem__(&mut self, m: &Bound<'_, PyAny>, c: &Bound<'_, PyAny>) -> PyResult<()> {
        let monomial: Vec<num_bigint::BigInt> = m.extract()?;
        if monomial.len() != self.value.ring().ngens() {
            return Err(PyValueError::new_err(format!(
                "invalid monomial {monomial:?}"
            )));
        }
        let coefficient = self.coef(c)?;
        bela_native::ops::polys::element_state::poly_set(
            &self.value.storage,
            monomial,
            coefficient,
        )
        .map_err(|e| crate::native::error(m.py(), e))
    }

    fn __delitem__(&mut self, m: &Bound<'_, PyAny>) -> PyResult<()> {
        let monomial = m.extract::<Vec<num_bigint::BigInt>>()?;
        let removed =
            bela_native::ops::polys::element_state::poly_remove(&self.value.storage, monomial)
                .map_err(|e| crate::native::error(m.py(), e))?;
        if removed {
            Ok(())
        } else {
            Err(PyKeyError::new_err(m.clone().unbind()))
        }
    }

    #[pyo3(signature = (m, default=None))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        m: &Bound<'py, PyAny>,
        default: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match self.lookup(m) {
            Some(c) => coef_out(py, &c, &self.value.ring().dom),
            None => Ok(default.unwrap_or_else(|| py.None().into_bound(py))),
        }
    }

    fn keys<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        if let super::value::PolyData::Wide(p) = self.value.snapshot() {
            return PyList::new(
                py,
                p.terms
                    .in_order()
                    .map(|(m, _)| PyTuple::new(py, m))
                    .collect::<PyResult<Vec<_>>>()?,
            );
        }
        let ms = self
            .small()?
            .terms
            .in_order()
            .map(|(m, _)| Tup(m.clone()))
            .collect::<Vec<_>>();
        Ok(ms.py(py)?.cast_into::<PyList>()?)
    }

    fn values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let _out = crate::polys::conv::with_out_dom(&self.value.ring().dom);
        let coefficients = match self.value.snapshot() {
            super::value::PolyData::Small(p) => p
                .terms
                .in_order()
                .map(|(_, c)| c.clone())
                .collect::<Vec<_>>(),
            super::value::PolyData::Wide(p) => p
                .terms
                .in_order()
                .map(|(_, c)| c.clone())
                .collect::<Vec<_>>(),
        };
        coefficients.py(py)
    }

    fn items<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let _out = crate::polys::conv::with_out_dom(&self.value.ring().dom);
        match self.value.snapshot() {
            super::value::PolyData::Small(p) => terms_py(
                py,
                p.terms
                    .in_order()
                    .map(|(m, c)| (m.clone(), c.clone()))
                    .collect(),
            ),
            super::value::PolyData::Wide(p) => {
                let result = PyList::empty(py);
                for (m, c) in p.terms.in_order() {
                    result.append((PyTuple::new(py, m)?, coef_out(py, c, &p.ring.dom)?))?;
                }
                Ok(result)
            }
        }
    }

    fn clear(&mut self) -> PyResult<()> {
        bela_native::ops::polys::element_state::update(&self.value.storage, |c| match c {
            Coef::Poly(p) => std::sync::Arc::make_mut(p).terms.clear(),
            Coef::BigPoly(p) => std::sync::Arc::make_mut(p).terms.clear(),
            _ => unreachable!(),
        })
        .map_err(|e| crate::host_attach(|py| crate::native::error(py, e)))
    }

    // -- properties -------------------------------------------------------------

    #[getter]
    fn is_generator(&self) -> PyResult<bool> {
        Ok(self.value.is_generator())
    }

    #[getter]
    fn is_ground(&self) -> PyResult<bool> {
        Ok(self.value.is_ground())
    }

    #[getter]
    fn is_monomial(&self) -> PyResult<bool> {
        Ok(self.value.is_monomial())
    }

    #[getter]
    fn is_term(&self) -> PyResult<bool> {
        Ok(self.__len__() <= 1)
    }

    #[getter]
    fn is_negative(&self) -> PyResult<bool> {
        Ok(self.k().is_negative(&self.value.lc()))
    }

    #[getter]
    fn is_positive(&self) -> PyResult<bool> {
        Ok(self.k().is_positive(&self.value.lc()))
    }

    #[getter]
    fn is_nonnegative(&self) -> PyResult<bool> {
        Ok(self.k().is_nonnegative(&self.value.lc()))
    }

    #[getter]
    fn is_nonpositive(&self) -> PyResult<bool> {
        Ok(self.k().is_nonpositive(&self.value.lc()))
    }

    #[getter]
    fn is_zero(&self) -> bool {
        self.value.is_zero()
    }

    #[getter]
    fn is_one(&self) -> bool {
        self.value.is_one()
    }

    #[getter]
    fn is_monic(&self) -> PyResult<bool> {
        Ok(self.k().is_one(&self.value.lc()))
    }

    #[getter]
    fn is_primitive(&self) -> PyResult<bool> {
        Ok(self.k().is_one(&self.value.content()))
    }

    #[getter]
    fn is_linear(&self) -> PyResult<bool> {
        Ok(self.value.is_linear())
    }

    #[getter]
    fn is_quadratic(&self) -> PyResult<bool> {
        Ok(self.value.is_quadratic())
    }

    #[getter]
    fn is_squarefree(&self, py: Python<'_>) -> PyResult<bool> {
        use bela_native::ops::slim_po3_sparse::{Predicate, predicate};
        predicate(&*self.small()?, Predicate::Squarefree).map_err(|e| crate::native::error(py, e))
    }

    #[getter]
    fn is_irreducible(&self, py: Python<'_>) -> PyResult<bool> {
        use bela_native::ops::slim_po3_sparse::{Predicate, predicate};
        predicate(&*self.small()?, Predicate::Irreducible).map_err(|e| crate::native::error(py, e))
    }

    #[getter]
    fn is_cyclotomic(&self, py: Python<'_>) -> PyResult<bool> {
        use bela_native::ops::slim_po3_sparse::{Predicate, predicate};
        predicate(&*self.small()?, Predicate::Cyclotomic).map_err(|e| crate::native::error(py, e))
    }

    // -- degrees and terms ------------------------------------------------------

    #[getter(LC)]
    fn lc<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        coef_out(py, &self.value.lc(), &self.value.ring().dom)
    }

    #[getter(LM)]
    fn lm<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Tup((&*self.small()?).lm()).py(py)
    }

    #[getter(LT)]
    fn lt<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let _out = crate::polys::conv::with_out_dom(&self.value.ring().dom);
        let (m, c) = (&*self.small()?).lt();
        (Tup(m), c).py(py)
    }

    // -- ground operations ------------------------------------------------------

    fn mul_monom(slf: &Bound<'_, Self>, monom: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), monom.clone()])?;
        crate::native::call(slf.py(), "PolyElement.mul_monom", &args, None)
    }

    fn mul_term(slf: &Bound<'_, Self>, term: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), term.clone()])?;
        crate::native::call(slf.py(), "PolyElement.mul_term", &args, None)
    }

    fn quo_term(slf: &Bound<'_, Self>, term: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), term.clone()])?;
        crate::native::call(slf.py(), "PolyElement.quo_term", &args, None)
    }

    // -- gcd --------------------------------------------------------------------

    // -- calculus ---------------------------------------------------------------

    fn diff(slf: &Bound<'_, Self>, x: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), x.clone()])?;
        crate::native::call(slf.py(), "PolyElement.diff", &args, None)
    }

    #[pyo3(signature = (*values))]
    fn __call__(slf: &Bound<'_, Self>, values: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(
            slf.py(),
            std::iter::once(slf.as_any().clone())
                .chain(values.iter())
                .collect::<Vec<_>>(),
        )?;
        crate::native::call(slf.py(), "PolyElement.__call__", &args, None)
    }

    #[pyo3(signature = (x, a=None))]
    fn evaluate(
        slf: &Bound<'_, Self>,
        x: &Bound<'_, PyAny>,
        a: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let args = PyTuple::new(
            py,
            [
                slf.as_any().clone(),
                x.clone(),
                a.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            ],
        )?;
        crate::native::call(py, "PolyElement.evaluate", &args, None)
    }

    #[pyo3(signature = (x, a=None))]
    fn subs(
        slf: &Bound<'_, Self>,
        x: &Bound<'_, PyAny>,
        a: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let args = PyTuple::new(
            py,
            [
                slf.as_any().clone(),
                x.clone(),
                a.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            ],
        )?;
        crate::native::call(py, "PolyElement.subs", &args, None)
    }

    fn coeff_wrt(
        slf: &Bound<'_, Self>,
        x: &Bound<'_, PyAny>,
        deg: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), x.clone(), deg.clone()])?;
        crate::native::call(slf.py(), "PolyElement.coeff_wrt", &args, None)
    }

    #[pyo3(signature = (g, x=None))]
    fn prem(
        slf: &Bound<'_, Self>,
        g: &Bound<'_, PyPolyElement>,
        x: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let args = PyTuple::new(
            py,
            [
                slf.as_any().clone(),
                g.as_any().clone(),
                x.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            ],
        )?;
        crate::native::call(py, "PolyElement.prem", &args, None)
    }

    #[pyo3(signature = (g, x=None))]
    fn pdiv(
        slf: &Bound<'_, Self>,
        g: &Bound<'_, PyPolyElement>,
        x: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let args = PyTuple::new(
            py,
            [
                slf.as_any().clone(),
                g.as_any().clone(),
                x.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            ],
        )?;
        crate::native::call(py, "PolyElement.pdiv", &args, None)
    }

    #[pyo3(signature = (g, x=None))]
    fn pquo(
        slf: &Bound<'_, Self>,
        g: &Bound<'_, PyPolyElement>,
        x: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let args = PyTuple::new(
            py,
            [
                slf.as_any().clone(),
                g.as_any().clone(),
                x.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            ],
        )?;
        crate::native::call(py, "PolyElement.pquo", &args, None)
    }

    #[pyo3(signature = (g, x=None))]
    fn pexquo(
        slf: &Bound<'_, Self>,
        g: &Bound<'_, PyPolyElement>,
        x: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let args = PyTuple::new(
            py,
            [
                slf.as_any().clone(),
                g.as_any().clone(),
                x.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            ],
        )?;
        crate::native::call(py, "PolyElement.pexquo", &args, None)
    }

    #[pyo3(signature = (g, x=None))]
    fn subresultants(
        slf: &Bound<'_, Self>,
        g: &Bound<'_, PyPolyElement>,
        x: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let args = PyTuple::new(
            py,
            [
                slf.as_any().clone(),
                g.as_any().clone(),
                x.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            ],
        )?;
        crate::native::call(py, "PolyElement.subresultants", &args, None)
    }
}

impl PyPolyElement {
    /// `p1 == p2`.
    fn eq(&self, p2: &Bound<'_, PyAny>) -> PyResult<bool> {
        let this = bela_native::Value::Shared(self.value.owner.object());
        let other = crate::native::convert::retained_value(p2);
        crate::native::with_ctx(p2.py(), |c| {
            bela_native::ops::slim_po3_sparse::equal(c, &this, &other)
        })
    }
}
