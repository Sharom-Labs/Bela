//! Bindings for SymPy's ground domains (`sympy.polys.domains`): the native
//! base class `Domain` holding a [`Dom`], whose Python subclasses
//! (`IntegerRing`, `PolynomialRing`, ...) are shells in
//! `python/sympy_bela/polys/domains`, and the element types.
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub(crate) mod convert;
pub(crate) mod elements;
pub(crate) mod errors;
mod flags;
pub(crate) mod mpq;
mod names;
mod new;
pub(crate) mod ops;
pub(crate) mod rings;
mod structure;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering};

use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType, PyWeakrefMethods, PyWeakrefReference};
use bela_polys::domain::Dom;

use convert::to_py;

/// A domain. The Python classes of SymPy's domain hierarchy subclass it;
/// domains made in Rust are instances of the class registered for their
/// kind (`_register_domains`).
#[pyclass(frozen, subclass, name = "Domain", module = "sympy_bela._sympy_bela")]
pub struct Domain {
    pub(crate) dom: Dom,
    // Immutable domains retain their logical parent through a tracked shared
    // anchor. Multiple wrappers do not create untraceable duplicate pins.
    parent: Mutex<Option<Py<crate::native::anchors::SharedOwnerRoot>>>,
}
impl Domain {
    fn encoded(_py: Python<'_>, dom: Dom) -> PyResult<Self> {
        // A definition-only domain was historically lazy. Its source parent
        // is materialized by the owner on demand, then retained exactly once.
        // Explicit from-parent construction uses compound_initializer instead.
        Ok(Self::plain(dom))
    }

    fn owned_attribute(&self, py: Python<'_>, name: &str) -> PyResult<Option<Obj>> {
        let parent = self
            .parent
            .lock()
            .unwrap()
            .as_ref()
            .map(|parent| parent.clone_ref(py));
        let parent = match parent {
            Some(parent) => parent,
            None => {
                if !bela_native::ops::slim_po3_boundary::needs_compound_domain_attribute(
                    &self.dom, name,
                ) {
                    // Match with_ctx's error handoff even on the pure decline.
                    crate::take_callback_error()?;
                    return Ok(None);
                }
                let data = crate::native::with_ctx(py, |c| {
                    bela_native::ops::slim_po3_boundary::compound_domain_attribute_owner(
                        c, &self.dom, name,
                    )
                })?;
                let Some(data) = data else {
                    return Ok(None);
                };
                let prepared = compound_initializer(py, &data)?;
                let candidate = prepared
                    .parent
                    .into_inner()
                    .unwrap()
                    .expect("prepared anchor");
                // Constructors/GC may reenter or release the GIL. No lock is
                // held across either construction or dropping a losing root.
                let parent = {
                    let mut slot = self.parent.lock().unwrap();
                    slot.get_or_insert_with(|| candidate.clone_ref(py))
                        .clone_ref(py)
                };
                drop(candidate);
                parent
            }
        };
        let Some(value) = parent.bind(py).get().value() else {
            return Ok(None);
        };
        crate::native::with_ctx(py, |c| {
            bela_native::ops::polys::compound_domain_owned::attribute(c, &self.dom, &value, name)
        })?
        .map(|value| crate::native::convert::to_py(py, value, None).map(Bound::unbind))
        .transpose()
    }

    fn plain(dom: Dom) -> Self {
        Self {
            dom,
            parent: Mutex::new(None),
        }
    }
}

/// Mechanical encoding of the native compound-domain carrier.
pub(crate) fn wrap_compound<'py>(
    py: Python<'py>,
    data: &bela_native::ops::polys::compound_domain_owned::CompoundDomain,
) -> PyResult<Bound<'py, PyAny>> {
    wrap_initialized(py, compound_initializer(py, data)?)
}

pub(crate) fn compound_initializer(
    py: Python<'_>,
    data: &bela_native::ops::polys::compound_domain_owned::CompoundDomain,
) -> PyResult<Domain> {
    let bela_native::Value::Shared(parent) = &data.parent else {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "expected a shared domain parent",
        ));
    };
    let parent = crate::native::anchors::shared(py, parent.clone())?;
    Ok(Domain {
        dom: data.definition.clone(),
        parent: Mutex::new(Some(parent)),
    })
}

thread_local! {
    /// The domain `wrap_dom` is making an object for.
    static PENDING: RefCell<Option<Domain>> = const { RefCell::new(None) };
}

/// The registered Python class of each kind of domain.
static CLASSES: Mutex<Option<HashMap<String, Py<PyType>>>> = Mutex::new(None);

/// The kind of a domain, naming its Python class.
pub(crate) fn kind(d: &Dom) -> &'static str {
    match d {
        Dom::ZZ => "ZZ",
        Dom::QQ => "QQ",
        Dom::FF(_) => "FF",
        Dom::ZZ_I => "ZZ_I",
        Dom::QQ_I => "QQ_I",
        Dom::RR(_) => "RR",
        Dom::CC(_) => "CC",
        Dom::EX(_) => "EX",
        Dom::EXRAW(_) => "EXRAW",
        Dom::Alg(_) => "Alg",
        Dom::Poly(_) => "Poly",
        Dom::Frac(_) => "Frac",
        Dom::FinExt(_) => "FinExt",
        Dom::Agca(r) => match **r {
            bela_polys::agca::AgcaRing::Global(_) => "GlobalPoly",
            bela_polys::agca::AgcaRing::Local(_) => "LocalPoly",
            bela_polys::agca::AgcaRing::Frac(_) => "OldFrac",
            bela_polys::agca::AgcaRing::Quot(_) => "Quot",
        },
    }
}

type FinExtObjects = HashMap<usize, Py<PyWeakrefReference>>;

/// Recover the Python owner of a particular native extension allocation.
/// Equal domains can have distinct owners; elements retain their own parent,
/// not the first equal domain ever constructed. The registry itself is weak.
static FINEXT_OBJECTS: Mutex<Option<FinExtObjects>> = Mutex::new(None);

/// Remember a finite extension's object (`MonogenicFiniteExtension.__init__`).
#[pyfunction]
fn _register_finite_extension(k: &Bound<'_, Domain>) -> PyResult<()> {
    let Dom::FinExt(e) = &k.get().dom else {
        unreachable!("a finite extension")
    };
    let reference = PyWeakrefReference::new(k.as_any())?.unbind();
    let mut objects = FINEXT_OBJECTS.lock().unwrap();
    let objects = objects.get_or_insert_with(HashMap::new);
    objects.retain(|_, reference| reference.bind(k.py()).upgrade().is_some());
    objects.insert(std::sync::Arc::as_ptr(e) as usize, reference);
    Ok(())
}

/// `ZZ` or `QQ` when `obj` is that domain's object of its registered class
/// (which holds nothing but the domain), so a native value can stand for
/// it: the shared operations then read it without a host object.
pub(crate) fn plain_dom(obj: &Bound<'_, PyAny>) -> Option<Dom> {
    // A type pointer comparison with the registered classes (no lock or
    // name lookup per argument).
    let t = obj.get_type_ptr();
    let want = if t == ZZ_TYPE.load(Ordering::Relaxed) {
        Dom::ZZ
    } else if t == QQ_TYPE.load(Ordering::Relaxed) {
        Dom::QQ
    } else {
        return None;
    };
    let d = obj.cast::<Domain>().ok()?;
    (d.get().dom == want).then_some(want)
}

static NATIVE_ONE: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();

/// Captured from the Rust pyclass before exposing its mutable frontend classes.
pub(crate) fn native_one_descriptor(py: Python<'_>) -> Option<&Bound<'_, PyAny>> {
    NATIVE_ONE.get(py).map(|value| value.bind(py))
}

/// Closed getter transport is possible only for this immutable scalar state;
/// an adopted logical source parent must retain its ordinary attribute path.
pub(crate) fn definition_only_integer(object: &Bound<'_, PyAny>) -> bool {
    plain_dom(object) == Some(Dom::ZZ)
        && object
            .cast::<Domain>()
            .is_ok_and(|value| value.get().parent.lock().unwrap().is_none())
}

/// The registered classes of `ZZ` and `QQ` (kept alive by `CLASSES`).
static ZZ_TYPE: AtomicPtr<pyo3::ffi::PyTypeObject> = AtomicPtr::new(std::ptr::null_mut());
static QQ_TYPE: AtomicPtr<pyo3::ffi::PyTypeObject> = AtomicPtr::new(std::ptr::null_mut());

/// The Python object of a domain: an instance of its kind's class.
pub(crate) fn wrap_dom(py: Python<'_>, d: Dom) -> PyResult<Bound<'_, PyAny>> {
    wrap_initialized(py, Domain::encoded(py, d)?)
}

fn wrap_initialized(py: Python<'_>, domain: Domain) -> PyResult<Bound<'_, PyAny>> {
    let d = &domain.dom;
    if let Dom::FinExt(e) = d {
        let reference = FINEXT_OBJECTS
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|m| m.get(&(std::sync::Arc::as_ptr(e) as usize)))
            .map(|reference| reference.clone_ref(py));
        if let Some(owner) = reference.and_then(|reference| reference.bind(py).upgrade()) {
            return Ok(owner);
        }
    }
    let cls = CLASSES
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|m| m.get(kind(&d)).map(|c| c.clone_ref(py)));
    match cls {
        Some(cls) => {
            let mut previous = PENDING.with(|p| p.replace(Some(domain)));
            // A custom constructor may return an existing object. Never
            // attach the new parent to that object after the callback,
            // nor leave the domain for the next object if it panics.
            let _scope = bela_core::unwind::OnDrop(|| {
                let unused = PENDING.with(|p| p.replace(previous.take()));
                drop(unused);
            });
            cls.bind(py).call0()
        }
        None => Ok(Bound::new(py, domain)?.into_any()),
    }
}

/// The domain of a Python domain object.
pub(crate) fn dom_of(obj: &Bound<'_, PyAny>) -> PyResult<Dom> {
    Ok(obj.cast::<Domain>()?.get().dom.clone())
}

/// Register the Python classes of the kinds of domains.
#[pyfunction]
fn _register_domains(classes: &Bound<'_, PyDict>) -> PyResult<()> {
    let mut m = HashMap::new();
    for (k, v) in classes.iter() {
        m.insert(k.extract::<String>()?, v.cast_into::<PyType>()?.unbind());
    }
    for (name, slot) in [("ZZ", &ZZ_TYPE), ("QQ", &QQ_TYPE)] {
        let t = m
            .get(name)
            .map_or(std::ptr::null_mut(), |c| c.as_ptr().cast());
        slot.store(t, Ordering::Relaxed);
    }
    *CLASSES.lock().unwrap() = Some(m);
    Ok(())
}

type Obj = Py<PyAny>;

fn out(py: Python<'_>, c: &bela_polys::domain::Coef, d: &Dom) -> PyResult<Obj> {
    Ok(to_py(py, c, d)?.unbind())
}

#[pymethods]
impl Domain {
    #[new]
    #[classmethod]
    #[pyo3(signature = (*args, **kwargs))]
    fn py_new(
        cls: &Bound<'_, PyType>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        if let Some(domain) = PENDING.with(|p| p.borrow_mut().take()) {
            return Ok(domain);
        }
        new::construct(cls, args, kwargs)
    }

    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        if let Ok(parent) = self.parent.try_lock()
            && let Some(parent) = &*parent
        {
            visit.call(parent)?;
        }
        Ok(())
    }

    fn __clear__(&self) {
        let released = match self.parent.try_lock() {
            Ok(mut parent) => parent.take(),
            Err(_) => return,
        };
        drop(released);
    }

    #[getter]
    fn _kind_of(&self) -> &'static str {
        kind(&self.dom)
    }

    /// `(kind, gens)` naming the domain for `Poly`'s native constructor
    /// (`"ZZ"`, `"QQ[]"` with the generators, `"RR_53"`, ...).
    fn _spec(&self) -> PyResult<(String, Vec<crate::Out>)> {
        structure::spec(&self.dom)
    }

    fn __str__(&self) -> String {
        self.dom.name()
    }

    fn __hash__(&self) -> u64 {
        bela_native_polys::ops::slim_po3_assembly::declared_domain_hash(kind(&self.dom), &self.dom)
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Obj> {
        let py = other.py();
        let eq = match other.cast::<Domain>() {
            Ok(o) => o.get().dom == self.dom,
            Err(_) => false,
        };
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

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        new::reduce(slf)
    }

    /// `is_ZZ`, `is_Field`, ... as attributes: the Python `Domain`'s
    /// `__getattr__` (a Python one keeps CPython's generic attribute lookup
    /// for found attributes, which a native `__getattr__` would wrap on
    /// every attribute read, `ZZ.add` included).
    fn _missing_attr(slf: &Bound<'_, Self>, name: &str) -> PyResult<Obj> {
        let py = slf.py();
        let dom = &slf.get().dom;
        if let Some(value) = slf.get().owned_attribute(py, name)? {
            return Ok(value);
        }
        if let Some(v) = flags::flag(dom, name) {
            return Ok(pyo3::types::PyBool::new(py, v)
                .to_owned()
                .into_any()
                .unbind());
        }
        structure::attr(py, dom, name).map_err(|e| {
            let missing = format!("' object has no attribute '{name}'");
            if e.is_instance_of::<pyo3::exceptions::PyAttributeError>(py)
                && e.value(py).to_string().ends_with(&missing)
                && let Ok(cls) = slf.get_type().name()
            {
                // As SymPy's: named by the domain's class.
                return pyo3::exceptions::PyAttributeError::new_err(format!(
                    "'{cls}' object has no attribute '{name}'"
                ));
            }
            e
        })
    }

    // -- elements --

    #[pyo3(signature = (*args))]
    fn __call__(slf: &Bound<'_, Self>, args: &Bound<'_, PyTuple>) -> PyResult<Obj> {
        new::call(slf, args)
    }

    #[pyo3(signature = (*args))]
    #[allow(clippy::new_ret_no_self)]
    fn new(slf: &Bound<'_, Self>, args: &Bound<'_, PyTuple>) -> PyResult<Obj> {
        new::call(slf, args)
    }

    #[pyo3(signature = (*args))]
    fn normal(slf: &Bound<'_, Self>, args: &Bound<'_, PyTuple>) -> PyResult<Obj> {
        new::call(slf, args)
    }

    #[getter]
    fn zero(&self, py: Python<'_>) -> PyResult<Obj> {
        if let Some(value) = self.owned_attribute(py, "zero")? {
            return Ok(value);
        }
        out(py, &self.dom.zero(), &self.dom)
    }

    #[getter]
    pub(crate) fn one(&self, py: Python<'_>) -> PyResult<Obj> {
        if let Some(value) = self.owned_attribute(py, "one")? {
            return Ok(value);
        }
        out(py, &self.dom.one(), &self.dom)
    }

    fn __contains__(&self, a: &Bound<'_, PyAny>) -> PyResult<bool> {
        ops::contains(&self.dom, a)
    }

    #[getter]
    fn dtype<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if let Some(value) = self.owned_attribute(py, "dtype")? {
            return Ok(value.into_bound(py));
        }
        structure::dtype(py, &self.dom)
    }

    #[getter]
    fn tp<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if let Some(value) = self.owned_attribute(py, "tp")? {
            return Ok(value.into_bound(py));
        }
        structure::dtype(py, &self.dom)
    }

    // -- arithmetic --

    // -- structure --
}

/// The domain of a `Poly`'s native representation.
#[pyfunction]
fn _poly_domain<'py>(py: Python<'py>, p: PyRef<'py, crate::PyPoly>) -> PyResult<Bound<'py, PyAny>> {
    wrap_dom(py, p.inner.dom.clone())
}

/// The domain named by `Poly`'s native domain spec (`"QQ[]"` and the
/// generators, ...).
#[pyfunction]
fn _domain_from_spec<'py>(
    py: Python<'py>,
    kind: &str,
    gens: Vec<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let gens = gens
        .iter()
        .map(crate::require)
        .collect::<PyResult<Vec<_>>>()?;
    let spec = crate::domain_spec(kind, gens)?;
    wrap_dom(py, crate::ctx().domain_of(&spec))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_poly_domain, m)?)?;
    m.add_function(wrap_pyfunction!(_domain_from_spec, m)?)?;
    m.add_function(wrap_pyfunction!(names::_domain_name_spec, m)?)?;
    m.add_function(wrap_pyfunction!(names::_ring_name_spec, m)?)?;
    m.add_class::<Domain>()?;
    NATIVE_ONE.get_or_try_init(m.py(), || -> PyResult<_> {
        Ok(m.py()
            .get_type::<Domain>()
            .getattr(pyo3::intern!(m.py(), "one"))?
            .unbind())
    })?;
    crate::core::signature::install_on(&m.getattr("Domain")?)?;
    m.add_class::<mpq::Mpq>()?;
    m.add_class::<elements::ModInt>()?;
    m.add_class::<elements::Gaussian>()?;
    m.add_class::<elements::GaussianInteger>()?;
    m.add_class::<elements::GaussianRational>()?;
    m.add_class::<elements::Expression>()?;
    m.add_class::<elements::Anp>()?;
    m.add_function(wrap_pyfunction!(_register_domains, m)?)?;
    m.add_function(wrap_pyfunction!(_register_finite_extension, m)?)?;
    flags::register(m)
}
