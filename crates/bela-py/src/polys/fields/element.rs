//! `FracElement`: a rational function `numer/denom`. The numerator and
//! denominator are `PolyElement` objects, shared as SymPy shares them.

use pyo3::IntoPyObjectExt;
use pyo3::basic::CompareOp;
use pyo3::exceptions::{PyValueError, PyZeroDivisionError};
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_polys::domain::{Coef, Dom};
use bela_polys::fields::SFrac;
use bela_polys::rings::SPoly;

use super::field::{PyFracField, field_obj};
use super::ops;
use crate::polys::rings::PyPolyElement;

type FractionViews = std::collections::HashMap<
    usize,
    (
        bela_native::shared::WeakObject,
        Py<pyo3::types::PyWeakrefReference>,
    ),
>;
static FRACTION_VIEWS: std::sync::Mutex<Option<FractionViews>> = std::sync::Mutex::new(None);
pub(crate) fn remember_fraction(object: &Bound<'_, PyFracElement>) -> PyResult<()> {
    let owner = object.get().owner.object();
    let reference = pyo3::types::PyWeakrefReference::new(object)?.unbind();
    let mut discarded = vec![];
    {
        let mut guard = FRACTION_VIEWS.lock().unwrap();
        let views = guard.get_or_insert_with(Default::default);
        if views.len() >= 128 && views.len() % 64 == 0 {
            let stale = views
                .iter()
                .filter(|(_, (owner, _))| !owner.is_alive())
                .map(|(key, _)| *key)
                .collect::<Vec<_>>();
            for key in stale {
                if let Some(old) = views.remove(&key) {
                    discarded.push(old);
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
pub(crate) fn owned_fraction<'py>(
    py: Python<'py>,
    owner: bela_native::shared::Shared<bela_native::ops::polys::element_state::Owner>,
) -> PyResult<Bound<'py, PyFracElement>> {
    use pyo3::types::PyWeakrefMethods;
    let reference = FRACTION_VIEWS.lock().unwrap().as_ref().and_then(|m| {
        m.get(&owner.object().identity())
            .map(|(_, r)| r.clone_ref(py))
    });
    if let Some(object) = reference.and_then(|r| r.bind(py).upgrade()) {
        return object.cast_into().map_err(Into::into);
    }
    let object = Bound::new(py, PyFracElement::from_owner(py, owner)?)?;
    remember_fraction(&object)?;
    Ok(object)
}
/// A rational function (SymPy's `FracElement`).
#[pyclass(
    frozen,
    weakref,
    name = "FracElement",
    module = "sympy_bela._sympy_bela.polys.fields"
)]
pub struct PyFracElement {
    pub owner: bela_native::shared::Shared<bela_native::ops::polys::element_state::Owner>,
    pub parent_view: std::sync::Mutex<Option<Py<PyFracField>>>,
    pub numer: Py<PyPolyElement>,
    pub denom: Py<PyPolyElement>,
}

impl PyFracElement {
    pub fn new(py: Python<'_>, f: SFrac) -> PyResult<Self> {
        Self::from_coefficient(py, &Coef::Frac(std::sync::Arc::new(f)))
    }
    pub(crate) fn from_owner(
        py: Python<'_>,
        owner: bela_native::shared::Shared<bela_native::ops::polys::element_state::Owner>,
    ) -> PyResult<Self> {
        use bela_native::ops::polys::{element_state as e, parents};
        let storage = owner.lock().unwrap().storage.clone();
        let Dom::Frac(ring) = storage.lock().unwrap().dom.clone() else {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "expected a fraction-field element",
            ));
        };
        let (numer, denom) = e::fraction_parts(&storage)
            .map_err(|e| crate::native::error(py, e))?
            .expect("fraction children");
        let parent = parents::state(ring.clone(), false);
        let project = |storage| {
            let owner =
                e::own(&storage, &parent.object()).map_err(|e| crate::native::error(py, e))?;
            crate::polys::rings::owned_element(py, owner).map(Bound::unbind)
        };
        Ok(Self {
            owner,
            parent_view: std::sync::Mutex::new(Some(field_obj(py, &ring)?.unbind())),
            numer: project(numer)?,
            denom: project(denom)?,
        })
    }

    pub fn is_wide(&self, py: Python<'_>) -> bool {
        self.numer.bind(py).borrow().value.is_wide() || self.denom.bind(py).borrow().value.is_wide()
    }

    pub fn coefficient(&self, _py: Python<'_>) -> Coef {
        bela_native::ops::polys::element_state::snapshot(&self.owner)
            .unwrap()
            .1
            .as_ref()
            .clone()
    }

    pub fn ring(&self, py: Python<'_>) -> std::sync::Arc<bela_polys::rings::PolyRing> {
        self.numer.bind(py).borrow().value.ring().clone()
    }

    pub fn from_coefficient(py: Python<'_>, c: &Coef) -> PyResult<Self> {
        use bela_native::ops::polys::{element_state as e, parents};
        let ring = match c {
            Coef::Frac(f) => f.numer.ring.clone(),
            Coef::BigFrac(f) => f.numer.ring.clone(),
            _ => {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "expected a fraction-field element",
                ));
            }
        };
        let parent = parents::state(ring.clone(), true);
        // Initialize the underlying ring's retained data graph before projecting children.
        parents::fraction_peers(&parent).map_err(|e| crate::native::error(py, e))?;
        let storage = e::storage(Dom::Frac(ring), c.clone());
        Self::from_owner(
            py,
            e::own(&storage, &parent.object()).map_err(|e| crate::native::error(py, e))?,
        )
    }

    /// The fraction (as its numerator and denominator are now).
    pub fn frac(&self, py: Python<'_>) -> PyResult<SFrac> {
        Ok(SFrac::raw(
            self.numer.bind(py).borrow().small()?.clone(),
            self.denom.bind(py).borrow().small()?.clone(),
        ))
    }
}

fn fe(py: Python<'_>, f: SFrac) -> PyResult<Py<PyAny>> {
    Ok(Bound::new(py, PyFracElement::new(py, f)?)?
        .into_any()
        .unbind())
}

#[pymethods]
impl PyFracElement {
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        visit.call(&self.numer)?;
        visit.call(&self.denom)?;
        if let Some(parent) = self.parent_view.lock().unwrap().as_ref() {
            visit.call(parent)?;
        }
        Ok(())
    }
    fn __clear__(&self) {
        let old = self.parent_view.lock().unwrap().take();
        drop(old);
    }
    /// A missing attribute, named as SymPy's.
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        Err(crate::polys::no_attribute(slf.as_any(), name, None))
    }

    #[new]
    #[pyo3(signature = (field, numer, denom=None))]
    fn py_new(
        py: Python<'_>,
        field: &Bound<'_, PyFracField>,
        numer: &Bound<'_, PyAny>,
        denom: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let r = crate::polys::rings::ring_obj(py, &field.get().ring)?;
        let n = r.get().new_elem(py, numer)?;
        let d = match denom.filter(|d| !d.is_none()) {
            Some(d) => r.get().new_elem(py, d)?,
            None => SPoly::one(&field.get().ring),
        };
        if d.is_zero() {
            return Err(PyZeroDivisionError::new_err("zero denominator"));
        }
        PyFracElement::new(py, SFrac::raw(n, d))
    }

    #[getter]
    fn numer(&self, py: Python<'_>) -> Py<PyPolyElement> {
        self.numer.clone_ref(py)
    }

    #[getter]
    fn denom(&self, py: Python<'_>) -> Py<PyPolyElement> {
        self.denom.clone_ref(py)
    }

    #[getter]
    fn field<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyFracField>> {
        field_obj(py, &self.ring(py))
    }

    #[pyo3(signature = (numer, denom=None))]
    fn raw_new(
        &self,
        py: Python<'_>,
        numer: &Bound<'_, PyAny>,
        denom: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let field = self.field(py)?;
        Ok(field.call_method1("raw_new", (numer, denom))?.unbind())
    }

    #[pyo3(name = "new")]
    fn new_like(
        &self,
        py: Python<'_>,
        numer: &Bound<'_, PyAny>,
        denom: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let field = self.field(py)?;
        Ok(field.call_method1("new", (numer, denom))?.unbind())
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        let me = slf.get();
        (
            slf.get_type(),
            (
                me.field(py)?,
                me.numer.clone_ref(py),
                me.denom.clone_ref(py),
            ),
        )
            .into_bound_py_any(py)
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        match op {
            CompareOp::Eq => Ok(ops::eq(py, self, other)?.into_bound_py_any(py)?.unbind()),
            CompareOp::Ne => Ok((!ops::eq(py, self, other)?).into_bound_py_any(py)?.unbind()),
            _ => Ok(py.NotImplemented()),
        }
    }

    fn __add__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '+', false)
    }

    fn __radd__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '+', true)
    }

    fn __sub__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '-', false)
    }

    fn __rsub__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '-', true)
    }

    fn __mul__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '*', false)
    }

    fn __rmul__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '*', true)
    }

    fn __truediv__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '/', false)
    }

    fn __rtruediv__(slf: &Bound<'_, Self>, g: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        ops::binary(slf, g, '/', true)
    }

    fn __pow__(
        &self,
        py: Python<'_>,
        n: i64,
        modulo: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let _ = modulo;
        let f = self.frac(py)?;
        if n >= 0 {
            let n = n as usize;
            return fe(py, SFrac::raw(f.numer.pow(n), f.denom.pow(n)));
        }
        if f.numer.is_zero() {
            return Err(PyZeroDivisionError::new_err(()));
        }
        let n = n.unsigned_abs() as usize;
        fe(py, SFrac::raw(f.denom.pow(n), f.numer.pow(n)))
    }

    fn diff(slf: &Bound<'_, Self>, x: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), x.clone()])?;
        crate::native::call(slf.py(), "FracElement.diff", &args, None)
    }

    #[pyo3(signature = (*values))]
    fn __call__(&self, py: Python<'_>, values: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
        let n = self.frac(py)?.ring.ngens();
        if values.is_empty() || values.len() > n {
            return Err(PyValueError::new_err(format!(
                "expected at least 1 and at most {n} values, got {}",
                values.len()
            )));
        }
        let gens = self.field(py)?.getattr("gens")?;
        let pairs: Vec<Bound<'_, PyAny>> = values
            .iter()
            .enumerate()
            .map(|(i, v)| PyTuple::new(py, [gens.get_item(i)?, v]).map(Bound::into_any))
            .collect::<PyResult<_>>()?;
        self.evaluate(py, &pyo3::types::PyList::new(py, pairs)?.into_any(), None)
    }

    #[pyo3(signature = (x, a=None))]
    fn evaluate(
        &self,
        py: Python<'_>,
        x: &Bound<'_, PyAny>,
        a: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let (n, d) = ops::subst(py, self, x, a, "evaluate")?;
        let ring = n.getattr("ring")?;
        let field = ring.call_method0("to_field")?;
        Ok(field.call_method1("new", (n, d))?.unbind())
    }

    #[pyo3(signature = (x, a=None))]
    fn subs(
        &self,
        py: Python<'_>,
        x: &Bound<'_, PyAny>,
        a: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let (n, d) = ops::subst(py, self, x, a, "subs")?;
        Ok(self.field(py)?.call_method1("new", (n, d))?.unbind())
    }

    #[pyo3(signature = (x, a=None))]
    fn compose(&self, x: &Bound<'_, PyAny>, a: Option<&Bound<'_, PyAny>>) -> PyResult<Py<PyAny>> {
        let _ = (x, a);
        Err(pyo3::exceptions::PyNotImplementedError::new_err("compose"))
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        ops::frac_str(py, self)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        ops::frac_str(py, self)
    }
}
