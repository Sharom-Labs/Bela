//! `FracField`: the field of rational functions in some generators over a
//! domain (the fractions of a `PolyRing`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyo3::exceptions::{PyNotImplementedError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyString, PyTuple};
use bela_polys::domain::{Coef, Dom};
use bela_polys::fields::SFrac;
use bela_polys::orderings::MonomialOrder;
use bela_polys::rings::{PolyRing, SPoly};
use bela_polytools::bridge::field_from_expr;

use super::element::PyFracElement;
use crate::polys::conv::convert_opt;
use crate::polys::errors::{coercion, perr};
use crate::polys::orderings::{order_obj, order_of};
use crate::polys::rings::{PyPolyElement, PyPolyRing, parse_symbols, ring_obj};
use crate::require;

/// A field of rational functions (SymPy's `FracField`).
#[pyclass(
    frozen,
    weakref,
    name = "FracField",
    module = "sympy_bela._sympy_bela.polys.fields"
)]
pub struct PyFracField {
    pub state: bela_native::ops::polys::parents::State,
    pub ring: Arc<PolyRing>,
    pub ring_view: Py<PyPolyRing>,
    pub gens_cache: Mutex<Option<Py<PyTuple>>>,
    pub dtype_cache: Mutex<Option<Py<PyAny>>>,
    pub zero_cache: Mutex<Option<Py<PyAny>>>,
    pub one_cache: Mutex<Option<Py<PyAny>>>,
}

type Registry = HashMap<
    usize,
    (
        std::sync::Weak<PolyRing>,
        Py<pyo3::types::PyWeakrefReference>,
    ),
>;
static FIELDS: Mutex<Option<Registry>> = Mutex::new(None);

/// The Python field object of the fractions over `ring`.
pub fn field_obj<'py>(py: Python<'py>, ring: &Arc<PolyRing>) -> PyResult<Bound<'py, PyFracField>> {
    use pyo3::types::PyWeakrefMethods;
    let reference = FIELDS.lock().unwrap().as_ref().and_then(|m| {
        m.get(&(Arc::as_ptr(ring) as usize))
            .map(|(_, v)| v.clone_ref(py))
    });
    if let Some(f) = reference.and_then(|r| r.bind(py).upgrade()) {
        return f.cast_into().map_err(Into::into);
    }
    let state = bela_native::ops::polys::parents::state(ring.clone(), true);
    bela_native::ops::polys::parents::fraction_peers(&state)
        .map_err(|e| crate::native::error(py, e))?;
    let domain_origin = state.lock().unwrap().domain_origin.clone();
    if let Some(origin) = domain_origin {
        let ring_state = bela_native::ops::polys::parents::state(ring.clone(), false);
        let old = ring_state.lock().unwrap().domain_origin.replace(origin);
        drop(old);
    }
    let ring_view = ring_obj(py, ring)?.unbind();
    let obj = Bound::new(
        py,
        PyFracField {
            state,
            ring: ring.clone(),
            ring_view,
            gens_cache: Mutex::new(None),
            dtype_cache: Mutex::new(None),
            zero_cache: Mutex::new(None),
            one_cache: Mutex::new(None),
        },
    )?;
    let reference = pyo3::types::PyWeakrefReference::new(&obj)?.unbind();
    let old = FIELDS
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(
            Arc::as_ptr(ring) as usize,
            (Arc::downgrade(ring), reference),
        );
    drop(old);
    Ok(obj)
}

pub fn felem(py: Python<'_>, f: SFrac) -> PyResult<PyFracElement> {
    PyFracElement::new(py, f)
}

impl PyFracField {
    fn project_peer<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let value = bela_native::ops::polys::parents::attribute(
            &bela_native::Ctx::new(crate::ctx(), &bela_native::NativeHost),
            &self.state,
            name,
        )
        .map_err(|e| crate::native::error(py, e))?;
        crate::native::convert::to_py(py, value, None)
    }
    fn constant<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        cache: &Mutex<Option<Py<PyAny>>>,
    ) -> PyResult<Bound<'py, PyFracElement>> {
        if let Some(value) = cache.lock().unwrap().as_ref() {
            return value.bind(py).clone().cast_into().map_err(Into::into);
        }
        let value = self.project_peer(py, name)?;
        let old = cache.lock().unwrap().replace(value.clone().unbind());
        drop(old);
        value.cast_into().map_err(Into::into)
    }
    fn ring_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyPolyRing>> {
        Ok(self.ring_view.bind(py).clone())
    }

    /// `field.new(numer, denom)`: in lowest terms.
    pub fn new_frac(&self, numer: SPoly, denom: SPoly) -> PyResult<SFrac> {
        SFrac::new(numer, denom).map_err(perr)
    }

    /// `field.ground_new(c)`, with a ground ring's field as the fallback.
    pub fn ground_new_obj(&self, c: &Bound<'_, PyAny>) -> PyResult<SFrac> {
        let k = &self.ring.dom;
        if let Some(a) = convert_opt(c, k)? {
            return self.new_frac(SPoly::ground(&self.ring, a), SPoly::one(&self.ring));
        }
        if !k.is_field() && k.has_assoc_field() {
            let f = k.get_field();
            if let Some(a) = convert_opt(c, &f)? {
                let n = k.convert_from(&f.numer(&a), &f).map_err(perr)?;
                let d = k.convert_from(&f.denom(&a), &f).map_err(perr)?;
                return Ok(SFrac::raw(
                    SPoly::ground(&self.ring, n),
                    SPoly::ground(&self.ring, d),
                ));
            }
        }
        Err(coercion(format!(
            "cannot convert {} to {}",
            c.repr()?,
            Dom::Frac(self.ring.clone()).name()
        )))
    }

    /// `field.field_new(element)`.
    pub fn field_new_obj(&self, py: Python<'_>, e: &Bound<'_, PyAny>) -> PyResult<SFrac> {
        let k = &self.ring.dom;
        if let Ok(f) = e.cast::<PyFracElement>() {
            let f = f.get().frac(py)?;
            if f.ring == self.ring {
                return Ok(f);
            }
            if *k == Dom::Frac(f.ring.clone()) || *k == Dom::Poly(f.ring.clone()) {
                return self.ground_new_obj(e);
            }
            return Err(PyNotImplementedError::new_err("conversion"));
        }
        if let Ok(p) = e.cast::<PyPolyElement>() {
            let p = p.borrow().small()?.clone();
            let (den, num) = p.clear_denoms();
            let num = if *k == Dom::Poly(num.ring.clone()) || *k == Dom::Frac(num.ring.clone()) {
                let c = k.convert_from(
                    &Coef::Poly(Arc::new(num.clone())),
                    &Dom::Poly(num.ring.clone()),
                );
                SPoly::ground(&self.ring, c.map_err(perr)?)
            } else {
                num.set_ring(&self.ring).map_err(perr)?
            };
            let den = k.convert_from(&den, &p.ring.dom.get_ring()).map_err(perr)?;
            return Ok(SFrac::raw(num, SPoly::ground(&self.ring, den)));
        }
        if let Ok(t) = e.cast::<PyTuple>() {
            if t.len() == 2 {
                let r = self.ring_py(py)?;
                let n = r.get().new_elem(py, &t.get_item(0)?)?;
                let d = r.get().new_elem(py, &t.get_item(1)?)?;
                return self.new_frac(n, d);
            }
        }
        if e.is_instance_of::<PyString>() {
            return Err(PyNotImplementedError::new_err("parsing"));
        }
        if let Ok(x) = require(e) {
            if !e.is_instance_of::<pyo3::types::PyInt>() {
                return self.from_expr_obj(&x, e);
            }
        }
        self.ground_new_obj(e)
    }

    fn from_expr_obj(&self, x: &bela_core::Expr, e: &Bound<'_, PyAny>) -> PyResult<SFrac> {
        field_from_expr(x, &self.ring).map_err(|_| {
            PyValueError::new_err(format!(
                "expected an expression convertible to a rational function in {}, got {}",
                self.describe(e.py()).unwrap_or_default(),
                e.str().map(|s| s.to_string()).unwrap_or_default()
            ))
        })
    }

    fn describe(&self, py: Python<'_>) -> PyResult<String> {
        let r = self.ring_py(py)?;
        let syms = r
            .get()
            .symbols
            .bind(py)
            .iter()
            .map(|s| Ok(s.str()?.to_string()))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(format!(
            "Rational function field in {} over {} with {} order",
            syms.join(", "),
            r.get().domain.bind(py).str()?,
            self.ring.order.name()
        ))
    }
}

#[pymethods]
impl PyFracField {
    #[new]
    #[pyo3(signature = (symbols, domain, order=None))]
    fn py_new(
        py: Python<'_>,
        symbols: &Bound<'_, PyAny>,
        domain: &Bound<'_, PyAny>,
        order: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyFracField>> {
        let syms = parse_symbols(symbols)?;
        let o = match order {
            Some(o) => order_of(o)?,
            None => MonomialOrder::Lex,
        };
        let r = PyPolyRing::build(py, syms, domain, o)?;
        let ring = r.get().ring.clone();
        Ok(field_obj(py, &ring)?.unbind())
    }

    fn __getnewargs__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let r = self.ring_py(py)?;
        let r = r.get();
        PyTuple::new(
            py,
            [
                r.symbols.bind(py).clone().into_any(),
                r.domain.bind(py).clone(),
                order_obj(py, self.ring.order)?,
            ],
        )
    }

    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        visit.call(&self.ring_view)?;
        if let Some(tuple) = self.gens_cache.lock().unwrap().as_ref() {
            visit.call(tuple)?;
        }
        if let Some(dtype) = self.dtype_cache.lock().unwrap().as_ref() {
            visit.call(dtype)?;
        }
        if let Some(value) = self.zero_cache.lock().unwrap().as_ref() {
            visit.call(value)?;
        }
        if let Some(value) = self.one_cache.lock().unwrap().as_ref() {
            visit.call(value)?;
        }
        Ok(())
    }
    fn __clear__(&self) {
        let old = self.gens_cache.lock().unwrap().take();
        drop(old);
        let old = self.dtype_cache.lock().unwrap().take();
        drop(old);
        let old = self.zero_cache.lock().unwrap().take();
        drop(old);
        let old = self.one_cache.lock().unwrap().take();
        drop(old);
    }
    fn __copy__(&self, py: Python<'_>) -> PyResult<Py<PyFracField>> {
        let state = bela_native::ops::polys::parents::fork(&self.state)
            .map_err(|e| crate::native::error(py, e))?;
        let ring = state.lock().unwrap().core.clone();
        let gens_cache = Mutex::new(Some(self.gens(py)?.unbind()));
        let object = Bound::new(
            py,
            Self {
                state,
                ring,
                ring_view: self.ring_view.clone_ref(py),
                gens_cache,
                dtype_cache: Mutex::new(Some(self.dtype(py)?.unbind())),
                zero_cache: Mutex::new(Some(self.zero(py)?.into_any().unbind())),
                one_cache: Mutex::new(Some(self.one(py)?.into_any().unbind())),
            },
        )?;
        let reference = pyo3::types::PyWeakrefReference::new(&object)?.unbind();
        let old = FIELDS
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(
                Arc::as_ptr(&object.get().ring) as usize,
                (Arc::downgrade(&object.get().ring), reference),
            );
        drop(old);
        Ok(object.unbind())
    }
    fn __reduce__<'py>(_slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        // Deepcopy/pickle traverse the underlying PolyRing's broken 1.14 state.
        Err(pyo3::exceptions::PyRuntimeError::new_err(
            "dictionary changed size during iteration",
        ))
    }

    fn __hash__(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ("FracField", &*self.ring).hash(&mut h);
        h.finish()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .cast::<PyFracField>()
            .is_ok_and(|o| o.get().ring == self.ring)
    }

    fn __ne__(&self, other: &Bound<'_, PyAny>) -> bool {
        !self.__eq__(other)
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        self.describe(py)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.describe(py)
    }

    #[getter]
    fn ring<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyPolyRing>> {
        self.ring_py(py)
    }

    #[getter]
    fn symbols(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        Ok(self.ring_py(py)?.get().symbols.clone_ref(py))
    }

    #[getter]
    fn ngens(&self) -> usize {
        self.ring.ngens()
    }

    #[getter]
    fn domain(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.ring_py(py)?.get().domain.clone_ref(py))
    }

    #[getter]
    fn order<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        order_obj(py, self.ring.order)
    }

    #[getter]
    fn gens<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        if let Some(tuple) = self.gens_cache.lock().unwrap().as_ref() {
            return Ok(tuple.bind(py).clone());
        }
        let tuple = self.project_peer(py, "gens")?.cast_into::<PyTuple>()?;
        let old = self
            .gens_cache
            .lock()
            .unwrap()
            .replace(tuple.clone().unbind());
        drop(old);
        Ok(tuple)
    }

    #[getter]
    fn zero<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyFracElement>> {
        self.constant(py, "zero", &self.zero_cache)
    }

    /// `K.dtype`: SymPy's `FracElement.raw_new` bound to the field's zero.
    #[getter]
    fn dtype<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if let Some(dtype) = self.dtype_cache.lock().unwrap().as_ref() {
            return Ok(dtype.bind(py).clone());
        }
        let dtype = self
            .project_peer(py, "_dtype_receiver")?
            .getattr("raw_new")?;
        let old = self
            .dtype_cache
            .lock()
            .unwrap()
            .replace(dtype.clone().unbind());
        drop(old);
        Ok(dtype)
    }

    #[getter]
    fn one<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyFracElement>> {
        self.constant(py, "one", &self.one_cache)
    }

    #[pyo3(signature = (numer, denom=None))]
    fn raw_new(
        &self,
        py: Python<'_>,
        numer: &Bound<'_, PyAny>,
        denom: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyFracElement> {
        let r = self.ring_py(py)?;
        let n = r.get().new_elem(py, numer)?;
        let d = match denom.filter(|d| !d.is_none()) {
            Some(d) => r.get().new_elem(py, d)?,
            None => SPoly::one(&self.ring),
        };
        if d.is_zero() {
            return Err(pyo3::exceptions::PyZeroDivisionError::new_err(
                "zero denominator",
            ));
        }
        felem(py, SFrac::raw(n, d))
    }

    #[pyo3(signature = (numer, denom=None))]
    fn new(
        &self,
        py: Python<'_>,
        numer: &Bound<'_, PyAny>,
        denom: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyFracElement> {
        let r = self.ring_py(py)?;
        let n = r.get().new_elem(py, numer)?;
        let d = match denom.filter(|d| !d.is_none()) {
            Some(d) => r.get().new_elem(py, d)?,
            None => SPoly::one(&self.ring),
        };
        felem(py, self.new_frac(n, d)?)
    }

    fn ground_new(&self, py: Python<'_>, e: &Bound<'_, PyAny>) -> PyResult<PyFracElement> {
        felem(py, self.ground_new_obj(e)?)
    }

    fn field_new(&self, py: Python<'_>, e: &Bound<'_, PyAny>) -> PyResult<PyFracElement> {
        felem(py, self.field_new_obj(py, e)?)
    }

    fn __call__(&self, py: Python<'_>, e: &Bound<'_, PyAny>) -> PyResult<PyFracElement> {
        self.field_new(py, e)
    }

    fn from_expr(&self, py: Python<'_>, expr: &Bound<'_, PyAny>) -> PyResult<PyFracElement> {
        let sympify = py.import("sympy_bela.sympy")?.getattr("sympify")?;
        let e = sympify.call1((expr,))?;
        let x = require(&e)?;
        felem(py, self.from_expr_obj(&x, &e)?)
    }

    fn __setattr__(&self, name: String, value: &Bound<'_, PyAny>) -> PyResult<()> {
        crate::polys::parent_attributes::set(&self.state, name, value)
    }
    fn __getattr__(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        if let Some(value) = crate::polys::parent_attributes::get(py, &self.state, name)? {
            return Ok(value.unbind());
        }
        let r = self.ring_py(py)?;
        for (i, s) in r.get().symbols.bind(py).iter().enumerate() {
            if s.get_type().name()? == "Symbol" && s.str()? == name {
                return Ok(self.gens(py)?.get_item(i)?.unbind());
            }
        }
        Err(pyo3::exceptions::PyAttributeError::new_err(format!(
            "'FracField' object has no attribute '{name}'"
        )))
    }
}
