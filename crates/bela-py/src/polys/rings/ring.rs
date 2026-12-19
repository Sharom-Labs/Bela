//! `PolyRing`: a ring of sparse polynomials in some generators over a
//! domain, with a monomial order.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyo3::exceptions::{PyNotImplementedError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyString, PyTuple};
use bela_polys::domain::{Coef, Dom};
use bela_polys::orderings::MonomialOrder;
use bela_polys::rings::{PolyRing, SPoly};
use bela_polytools::bridge::gen_expr;

use super::element::{PyPolyElement, elem};
use crate::polys::conv::{convert_py, dom_of, dom_to_py};
use crate::polys::errors::perr;
use crate::polys::orderings::{order_obj, order_of};
use crate::{Out, require};

/// A ring of polynomials (SymPy's `PolyRing`).
#[pyclass(
    frozen,
    weakref,
    name = "PolyRing",
    module = "sympy_bela._sympy_bela.polys.rings"
)]
pub struct PyPolyRing {
    projections: Mutex<Projections>,
    pub state: bela_native::ops::polys::parents::State,
    pub ring: Arc<PolyRing>,
    pub domain: Py<PyAny>,
    pub symbols: Py<PyTuple>,
}

#[derive(Default)]
struct Projections {
    gens: Option<Py<PyAny>>,
    dtype: Option<Py<PyAny>>,
}
type Registry = HashMap<
    usize,
    (
        std::sync::Weak<PolyRing>,
        Py<pyo3::types::PyWeakrefReference>,
    ),
>;
static RINGS: Mutex<Option<Registry>> = Mutex::new(None);
fn cached<'py>(py: Python<'py>, ring: &Arc<PolyRing>) -> Option<Bound<'py, PyPolyRing>> {
    use pyo3::types::PyWeakrefMethods;
    let reference = RINGS
        .lock()
        .unwrap()
        .as_ref()?
        .get(&(Arc::as_ptr(ring) as usize))?
        .1
        .clone_ref(py);
    reference.bind(py).upgrade()?.cast_into().ok()
}

/// The Python ring object of a ring (one per ring, as SymPy caches them).
pub fn ring_obj<'py>(py: Python<'py>, ring: &Arc<PolyRing>) -> PyResult<Bound<'py, PyPolyRing>> {
    if let Some(r) = cached(py, ring) {
        return Ok(r);
    }
    let state = bela_native::ops::polys::parents::state(ring.clone(), false);
    let origin = state.lock().unwrap().domain_origin.clone();
    let domain = match origin {
        Some(origin) => crate::native::convert::to_py(py, origin, None)?,
        None => crate::polys::parent_attributes::domain_view(py, &ring.dom)?,
    }
    .unbind();
    let syms = ring.symbols.iter().map(|g| Out(gen_expr(g)));
    let symbols = PyTuple::new(py, syms)?.unbind();
    let obj = Bound::new(
        py,
        PyPolyRing {
            projections: Mutex::new(Projections::default()),
            state,
            ring: ring.clone(),
            domain,
            symbols,
        },
    )?;
    register(ring, &obj)?;
    Ok(obj)
}

fn register(ring: &Arc<PolyRing>, obj: &Bound<'_, PyPolyRing>) -> PyResult<()> {
    let reference = pyo3::types::PyWeakrefReference::new(obj)?.unbind();
    let mut discarded = Vec::new();
    {
        let mut guard = RINGS.lock().unwrap();
        let cache = guard.get_or_insert_with(HashMap::new);
        if cache.len() >= 128 && cache.len() % 64 == 0 {
            let stale = cache
                .iter()
                .filter(|(_, (owner, _))| owner.strong_count() == 0)
                .map(|(key, _)| *key)
                .collect::<Vec<_>>();
            for key in stale {
                if let Some(entry) = cache.remove(&key) {
                    discarded.push(entry);
                }
            }
        }
        if let Some(old) = cache.insert(
            Arc::as_ptr(ring) as usize,
            (Arc::downgrade(ring), reference),
        ) {
            discarded.push(old);
        }
    }
    drop(discarded);
    Ok(())
}

/// `_parse_symbols(symbols)`: generators from a string of names, an
/// expression, or a sequence of names or of expressions.
pub fn parse_symbols<'py>(syms: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let py = syms.py();
    let value = crate::native::convert::retained_value(syms);
    let symbols = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_po3_parents::parse_symbols(c, &value)
    })?;
    symbols
        .into_iter()
        .map(|value| crate::native::convert::to_py(py, value, None))
        .collect()
}

/// `DomainOpt.preprocess(domain)` for a ring: the Python domain and its
/// `bela-polys` domain.
pub fn domain_arg<'py>(obj: &Bound<'py, PyAny>) -> PyResult<(Bound<'py, PyAny>, Dom)> {
    let py = obj.py();
    if let Ok(r) = obj.cast::<PyPolyRing>() {
        let d = Dom::Poly(r.get().ring.clone());
        return Ok((dom_to_py(py, &d)?, d));
    }
    if let Ok(f) = obj.cast::<crate::polys::fields::PyFracField>() {
        let d = Dom::Frac(f.get().ring.clone());
        return Ok((dom_to_py(py, &d)?, d));
    }
    if obj.is_instance_of::<PyString>() {
        let o = crate::polys::polyoptions::domain_preprocess(obj)?;
        let d = dom_of(&o)?;
        return Ok((o, d));
    }
    Ok((obj.clone(), dom_of(obj)?))
}

impl PyPolyRing {
    fn project_peer<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let cached = if name == "gens" {
            self.projections
                .lock()
                .unwrap()
                .gens
                .as_ref()
                .map(|v| v.clone_ref(py))
        } else {
            None
        };
        if let Some(value) = cached {
            return Ok(value.bind(py).clone());
        }
        let value = bela_native::ops::polys::parents::attribute(
            &bela_native::Ctx::new(crate::ctx(), &bela_native::NativeHost),
            &self.state,
            name,
        )
        .map_err(|e| crate::native::error(py, e))?;
        let value = crate::native::convert::to_py(py, value, None)?;
        if name == "gens" {
            let old = self
                .projections
                .lock()
                .unwrap()
                .gens
                .replace(value.clone().unbind());
            drop(old);
        }
        Ok(value)
    }
    /// A ring with the given generators (expressions), domain and order.
    pub fn build<'py>(
        py: Python<'py>,
        symbols: Vec<Bound<'py, PyAny>>,
        domain: &Bound<'py, PyAny>,
        order: MonomialOrder,
    ) -> PyResult<Bound<'py, PyPolyRing>> {
        let (dobj, dom) = domain_arg(domain)?;
        let exprs = symbols.iter().map(require).collect::<PyResult<Vec<_>>>()?;
        let ring = crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_po3_parents::build(c, exprs, dom, order)
        })?;
        let obj = Bound::new(
            py,
            PyPolyRing {
                projections: Mutex::new(Projections::default()),
                state: bela_native::ops::polys::parents::state(ring.clone(), false),
                ring: ring.clone(),
                domain: dobj.unbind(),
                symbols: PyTuple::new(py, symbols)?.unbind(),
            },
        )?;
        register(&ring, &obj)?;
        Ok(obj)
    }

    /// `ring.index(gen)`.
    pub fn index_of(&self, r#gen: Option<&Bound<'_, PyAny>>) -> PyResult<i64> {
        let value = r#gen.map(crate::native::convert::retained_value);
        crate::host_attach(|py| {
            crate::native::with_ctx(py, |c| {
                bela_native::ops::slim_po3_parents::index(c, &self.ring, value.as_ref())
            })
        })
    }

    /// `ring.domain_new(a)`.
    pub fn coef(&self, a: &Bound<'_, PyAny>) -> PyResult<Coef> {
        convert_py(a, &self.ring.dom)
    }

    /// `ring.from_dict(d, orig_domain)`.
    pub fn from_dict_obj(
        &self,
        d: &Bound<'_, PyAny>,
        orig: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<SPoly> {
        let d = d.cast::<PyDict>()?;
        let mut terms = vec![];
        for (m, c) in d.iter() {
            terms.push((self.monom(&m)?, self.coef_from(&c, orig)?));
        }
        Ok(SPoly::from_terms(&self.ring, terms))
    }

    pub(crate) fn from_dict_any(
        &self,
        d: &Bound<'_, PyAny>,
        orig: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<PyPolyElement> {
        use bela_polys::rings::big::BigPoly;
        let d = d.cast::<PyDict>()?;
        let mut small = Vec::new();
        let mut wide: Option<Vec<(Vec<num_bigint::BigInt>, Coef)>> = None;
        for (m, c) in d.iter() {
            let coefficient = self.coef_from(&c, orig)?;
            if wide.is_none()
                && let Ok(monomial) = m.extract::<Vec<usize>>()
                && monomial.iter().all(|e| {
                    u64::try_from(*e).is_ok_and(|n| n <= bela_polys::rings::big::MAX_EXPONENT)
                })
            {
                if monomial.len() != self.ring.ngens() {
                    self.monom(&m)?;
                }
                small.push((monomial, coefficient));
                continue;
            }
            let monomial: Vec<num_bigint::BigInt> = m.extract()?;
            if monomial.len() != self.ring.ngens() {
                return Err(PyValueError::new_err(format!(
                    "invalid monomial {monomial:?}"
                )));
            }
            let terms = wide.get_or_insert_with(|| {
                small
                    .drain(..)
                    .map(|(m, c)| (m.into_iter().map(num_bigint::BigInt::from).collect(), c))
                    .collect()
            });
            terms.push((monomial, coefficient));
        }
        Ok(match wide {
            Some(terms) => PyPolyElement::from_coefficient(
                bela_polys::domain::wide::pack_polynomial(BigPoly::from_terms(&self.ring, terms)),
            ),
            None => elem(SPoly::from_terms(&self.ring, small)),
        })
    }

    pub(crate) fn coef_from(
        &self,
        c: &Bound<'_, PyAny>,
        orig: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Coef> {
        match orig.filter(|o| !o.is_none()) {
            Some(o) => {
                let k0 = dom_of(o)?;
                let a = convert_py(c, &k0)?;
                self.ring.dom.convert_from(&a, &k0).map_err(perr)
            }
            None => self.coef(c),
        }
    }

    pub fn monom(&self, m: &Bound<'_, PyAny>) -> PyResult<Vec<usize>> {
        let m: Vec<usize> = if m.is_instance_of::<PyInt>() {
            vec![m.extract()?]
        } else {
            m.extract()?
        };
        if m.len() != self.ring.ngens() {
            return Err(PyValueError::new_err(format!("invalid monomial {m:?}")));
        }
        if let Some(e) = m
            .iter()
            .find(|&&e| e as u64 > bela_polys::rings::big::MAX_EXPONENT)
        {
            return Err(crate::polys::errors::perr(
                bela_polys::rings::big::too_large(e),
            ));
        }
        Ok(m)
    }

    /// Decode a private coefficient transport through the shared source operation.
    /// Conversion policy belongs to the operation, not this retained DTO view.
    pub fn new_elem(&self, py: Python<'_>, e: &Bound<'_, PyAny>) -> PyResult<SPoly> {
        let value = if e.is_instance_of::<PyPolyElement>() {
            crate::native::to_value(e)?
        } else {
            crate::native::retained_value(e)
        };
        self.source_polynomial(
            py,
            &bela_native::ops::slim_po3_parent_coercion::RING_NEW,
            value,
        )
    }

    fn source_polynomial(
        &self,
        py: Python<'_>,
        op: &'static bela_native::Op,
        value: bela_native::Value,
    ) -> PyResult<SPoly> {
        crate::native::with_ctx(py, |c| {
            let value = bela_native::ops::slim_po3_boundary::result(c, value)?;
            let parent =
                bela_native::ops::slim_po3_publish::definition_parent(c, &self.ring, false)?;
            let arguments = bela_native::bind(
                op,
                vec![parent, value],
                Vec::<(String, bela_native::Value)>::new(),
            )?;
            let value = op.run(c, &arguments)?;
            Ok(bela_native::ops::slim_po3_sparse::small(c, &value)?
                .as_ref()
                .clone())
        })
    }

    fn sym_items<'py>(&self, py: Python<'py>) -> Vec<Bound<'py, PyAny>> {
        self.symbols.bind(py).iter().collect()
    }
}

/// The objects of a sequence or generator argument, flattened.
fn call_variadic(
    slf: &Bound<'_, PyPolyRing>,
    name: &str,
    values: &Bound<'_, PyTuple>,
) -> PyResult<Py<PyAny>> {
    let args = PyTuple::new(
        slf.py(),
        std::iter::once(slf.as_any().clone())
            .chain(values.iter())
            .collect::<Vec<_>>(),
    )?;
    crate::native::call(slf.py(), name, &args, None)
}

#[pymethods]
impl PyPolyRing {
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        visit.call(&self.domain)?;
        visit.call(&self.symbols)?;
        let p = self.projections.lock().unwrap();
        for value in [&p.gens, &p.dtype].into_iter().flatten() {
            visit.call(value)?;
        }
        Ok(())
    }
    fn __clear__(&self) {
        let old = std::mem::take(&mut *self.projections.lock().unwrap());
        drop(old);
    }
    #[new]
    #[pyo3(signature = (symbols, domain, order=None))]
    fn py_new(
        py: Python<'_>,
        symbols: &Bound<'_, PyAny>,
        domain: &Bound<'_, PyAny>,
        order: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyPolyRing>> {
        let syms = parse_symbols(symbols)?;
        let o = match order {
            Some(o) => order_of(o)?,
            None => MonomialOrder::Lex,
        };
        let r = PyPolyRing::build(py, syms, domain, o)?;
        Ok(r.unbind())
    }

    fn __reduce__<'py>(_slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        // SymPy 1.14 mutates its state dictionary while iterating it.
        Err(pyo3::exceptions::PyRuntimeError::new_err(
            "dictionary changed size during iteration",
        ))
    }

    fn __hash__(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.ring.hash(&mut h);
        h.finish()
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        let syms = self
            .sym_items(py)
            .iter()
            .map(|s| Ok(s.str()?.to_string()))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(format!(
            "Polynomial ring in {} over {} with {} order",
            syms.join(", "),
            self.domain.bind(py).str()?,
            self.ring.order.name()
        ))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.__str__(py)
    }

    #[getter]
    fn symbols(&self, py: Python<'_>) -> Py<PyTuple> {
        self.symbols.clone_ref(py)
    }

    #[getter]
    fn domain(&self, py: Python<'_>) -> Py<PyAny> {
        self.domain.clone_ref(py)
    }

    #[getter]
    fn ngens(&self) -> usize {
        self.ring.ngens()
    }

    #[getter]
    fn order<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        order_obj(py, self.ring.order)
    }

    #[getter]
    fn gens<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.project_peer(py, "gens")?
            .cast_into()
            .map_err(Into::into)
    }

    #[getter]
    fn zero_monom<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.ring.zero_monom())
    }

    /// `R.dtype`: SymPy's `PolyElement.new` bound to the ring's zero.
    #[getter]
    fn dtype<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if let Some(value) = &self.projections.lock().unwrap().dtype {
            return Ok(value.bind(py).clone());
        }
        let dtype = self.project_peer(py, "zero")?.getattr("new")?;
        let old = self
            .projections
            .lock()
            .unwrap()
            .dtype
            .replace(dtype.clone().unbind());
        drop(old);
        Ok(dtype)
    }

    #[getter]
    fn zero<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyPolyElement>> {
        self.project_peer(py, "zero")?
            .cast_into()
            .map_err(Into::into)
    }

    #[getter]
    fn one<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyPolyElement>> {
        self.project_peer(py, "one")?
            .cast_into()
            .map_err(Into::into)
    }

    #[getter]
    fn is_univariate(&self) -> bool {
        self.ring.ngens() == 1
    }

    #[getter]
    fn is_multivariate(&self) -> bool {
        self.ring.ngens() > 1
    }

    fn ring_new(&self, py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<PyPolyElement> {
        if element.is_instance_of::<PyDict>() {
            return self.from_dict_any(element, None);
        }
        if let Ok(p) = element.cast::<PyPolyElement>()
            && p.borrow().value.ring() == &self.ring
        {
            return Ok(PyPolyElement::from_coefficient(
                p.borrow().value.coefficient(),
            ));
        }
        Ok(elem(self.new_elem(py, element)?))
    }

    fn __call__(&self, py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<PyPolyElement> {
        self.ring_new(py, element)
    }

    fn from_expr(&self, py: Python<'_>, expr: &Bound<'_, PyAny>) -> PyResult<PyPolyElement> {
        let x = require(expr)?;
        Ok(elem(self.source_polynomial(
            py,
            &bela_native::ops::slim_po3_parent_coercion::RING_FROM_EXPR,
            bela_native::Value::Expr(x),
        )?))
    }

    #[pyo3(signature = (*objs))]
    fn add(slf: &Bound<'_, Self>, objs: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
        call_variadic(slf, "PolyRing.add", objs)
    }

    #[pyo3(signature = (*objs))]
    fn mul(slf: &Bound<'_, Self>, objs: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
        call_variadic(slf, "PolyRing.mul", objs)
    }

    #[pyo3(signature = (*gens))]
    fn drop_to_ground(slf: &Bound<'_, Self>, gens: &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>> {
        call_variadic(slf, "PolyRing.drop_to_ground", gens)
    }

    fn compose(slf: &Bound<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), other.clone()])?;
        crate::native::call(slf.py(), "PolyRing.compose", &args, None)
    }

    fn add_gens(slf: &Bound<'_, Self>, symbols: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let args = PyTuple::new(slf.py(), [slf.as_any().clone(), symbols.clone()])?;
        crate::native::call(slf.py(), "PolyRing.add_gens", &args, None)
    }

    fn from_dense<'py>(
        slf: &Bound<'py, Self>,
        element: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        super::compat::from_dense(slf, element)
    }

    fn to_dense<'py>(
        &self,
        py: Python<'py>,
        element: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let _out = crate::polys::conv::with_out_dom(&self.ring.dom);
        use crate::polys::conv::Py2;
        self.new_elem(py, element)?.to_dense().py(py)
    }

    fn wrap(&self, py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<PyPolyElement> {
        if let Ok(p) = element.cast::<PyPolyElement>() {
            if p.borrow().small()?.ring != self.ring {
                return Err(PyNotImplementedError::new_err("domain conversions"));
            }
        }
        Ok(elem(self.new_elem(py, element)?))
    }

    fn __setattr__(&self, name: String, value: &Bound<'_, PyAny>) -> PyResult<()> {
        crate::polys::parent_attributes::set(&self.state, name, value)
    }
    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let me = slf.get();
        if let Some(value) = crate::polys::parent_attributes::get(py, &me.state, name)? {
            return Ok(value.unbind());
        }
        for (i, s) in me.sym_items(py).iter().enumerate() {
            if s.get_type().name()? == "Symbol" && s.str()? == name {
                return Ok(me.gens(py)?.get_item(i)?.unbind());
            }
        }
        Err(pyo3::exceptions::PyAttributeError::new_err(format!(
            "'PolyRing' object has no attribute '{name}'"
        )))
    }
}
