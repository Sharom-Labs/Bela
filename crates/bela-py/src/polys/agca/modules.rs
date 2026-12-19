//! `sympy.polys.agca.modules` in Python: the module classes over
//! `bela_polys::agca::Module`, their elements, and `ModuleOrder`.

use std::sync::Arc;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyString, PyTuple};
use bela_polys::agca::module::{FreeKind, SubKind};
use bela_polys::agca::{AgcaRing, Input, ModKind, Module, Vector};
use bela_polys::domain::Dom;

use super::elements::{elem_str, to_py};
use super::ideals::PyIdeal;
use crate::polys::conv::convert_py;
use crate::polys::domains::{dom_of, wrap_dom};
use crate::polys::errors::perr;

type Obj<'py> = Bound<'py, PyAny>;

/// An input owning its data.
pub(crate) enum In {
    Elem(Arc<Module>, Vector),
    Seq(Vector),
    Zero,
}

impl In {
    pub(crate) fn as_input(&self) -> Input<'_> {
        match self {
            In::Elem(m, v) => Input::Elem(m, v),
            In::Seq(v) => Input::Seq(v.clone()),
            In::Zero => Input::Zero,
        }
    }
}

/// `elem` as an input to a module over `ring`: a module element, `0`, or
/// an iterable of ring elements (`CoercionFailed` otherwise).
pub(crate) fn input(elem: &Obj<'_>, ring: &Dom) -> PyResult<In> {
    if let Some(e) = super::vectors::snapshot(elem)? {
        return Ok(In::Elem(e.module.clone(), e.data.clone()));
    }
    if elem.is_exact_instance_of::<PyInt>() && elem.extract::<i64>().is_ok_and(|n| n == 0) {
        return Ok(In::Zero);
    }
    let iterable = !elem.is_instance_of::<PyString>()
        && !elem.is_instance_of::<crate::PyExpr>()
        && elem.try_iter().is_ok();
    if iterable {
        let v = elem
            .try_iter()?
            .map(|x| convert_py(&x?, ring))
            .collect::<PyResult<Vec<_>>>()?;
        return Ok(In::Seq(v));
    }
    Err(crate::polys::errors::coercion(format!(
        "can't convert {} to a module element",
        elem.repr()?
    )))
}

/// Whether `e` is SymPy's `CoercionFailed`.
pub(crate) fn is_coercion(py: Python<'_>, e: &PyErr) -> bool {
    e.is_instance_of::<crate::CoercionFailed>(py)
}

/// `Module`: the base of the module classes.
#[pyclass(
    subclass,
    frozen,
    weakref,
    name = "Module",
    module = "sympy.polys.agca.modules"
)]
pub struct PyModuleBase {
    pub(crate) m: Arc<Module>,
}

macro_rules! module_class {
    ($rs:ident, $base:ty, $name:literal, $($sub:ident)?) => {
        #[pyclass(extends = $base, $($sub,)? frozen, name = $name, module = "sympy.polys.agca.modules")]
        pub struct $rs;
    };
}

module_class!(PyFreeModule, PyModuleBase, "FreeModule", subclass);
module_class!(PyFreeModulePolyRing, PyFreeModule, "FreeModulePolyRing",);
module_class!(
    PyFreeModuleQuotientRing,
    PyFreeModule,
    "FreeModuleQuotientRing",
);
module_class!(PySubModule, PyModuleBase, "SubModule", subclass);
module_class!(PySubModulePolyRing, PySubModule, "SubModulePolyRing",);
module_class!(
    PySubModuleQuotientRing,
    PySubModule,
    "SubModuleQuotientRing",
);
module_class!(PySubQuotientModule, PySubModule, "SubQuotientModule",);
module_class!(PyQuotientModule, PyModuleBase, "QuotientModule",);

/// The class of stored module data, without allocating a Python module.
pub(crate) fn module_type<'py>(py: Python<'py>, m: &Module) -> Bound<'py, pyo3::types::PyType> {
    match &m.kind {
        ModKind::Free(FreeKind::Plain) => py.get_type::<PyFreeModule>(),
        ModKind::Free(FreeKind::PolyRing) => py.get_type::<PyFreeModulePolyRing>(),
        ModKind::Free(FreeKind::QuotientRing { .. }) => py.get_type::<PyFreeModuleQuotientRing>(),
        ModKind::Sub(s) => match &s.kind {
            SubKind::PolyRing { .. } => py.get_type::<PySubModulePolyRing>(),
            SubKind::QuotientRing { .. } => py.get_type::<PySubModuleQuotientRing>(),
            SubKind::SubQuotient { .. } => py.get_type::<PySubQuotientModule>(),
        },
        ModKind::Quotient { .. } => py.get_type::<PyQuotientModule>(),
    }
}

/// The Python object of a module, of the class of its kind.
pub(crate) fn wrap_module(py: Python<'_>, m: Arc<Module>) -> PyResult<Obj<'_>> {
    wrap_module_impl(py, m, false)
}
pub(crate) fn wrap_cached_module(py: Python<'_>, m: Arc<Module>) -> PyResult<Obj<'_>> {
    wrap_module_impl(py, m, true)
}
fn wrap_module_impl(py: Python<'_>, m: Arc<Module>, cache_result: bool) -> PyResult<Obj<'_>> {
    use pyo3::types::{PyWeakrefMethods, PyWeakrefReference};
    type Entry = (std::sync::Weak<Module>, Py<PyWeakrefReference>);
    static WRAPPERS: std::sync::Mutex<Option<std::collections::HashMap<usize, Entry>>> =
        std::sync::Mutex::new(None);
    let identity = Arc::as_ptr(&m) as usize;
    let existing = WRAPPERS
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|cache| cache.get(&identity).map(|(_, object)| object.clone_ref(py)));
    if let Some(existing) = existing.and_then(|reference| reference.bind(py).upgrade()) {
        return Ok(existing);
    }
    let base = PyClassInitializer::from(PyModuleBase { m: m.clone() });
    let object = match &m.kind {
        ModKind::Free(k) => {
            let f = base.add_subclass(PyFreeModule);
            match k {
                FreeKind::Plain => Bound::new(py, f)?.into_any(),
                FreeKind::PolyRing => {
                    Bound::new(py, f.add_subclass(PyFreeModulePolyRing))?.into_any()
                }
                FreeKind::QuotientRing { .. } => {
                    Bound::new(py, f.add_subclass(PyFreeModuleQuotientRing))?.into_any()
                }
            }
        }
        ModKind::Sub(s) => {
            let b = base.add_subclass(PySubModule);
            match &s.kind {
                SubKind::PolyRing { .. } => {
                    Bound::new(py, b.add_subclass(PySubModulePolyRing))?.into_any()
                }
                SubKind::QuotientRing { .. } => {
                    Bound::new(py, b.add_subclass(PySubModuleQuotientRing))?.into_any()
                }
                SubKind::SubQuotient { .. } => {
                    Bound::new(py, b.add_subclass(PySubQuotientModule))?.into_any()
                }
            }
        }
        ModKind::Quotient { .. } => Bound::new(py, base.add_subclass(PyQuotientModule))?.into_any(),
    };
    if !cache_result {
        return Ok(object);
    }
    let reference = PyWeakrefReference::new(&object)?.unbind();
    let mut discarded = Vec::new();
    {
        let mut guard = WRAPPERS.lock().unwrap();
        let cache = guard.get_or_insert_with(std::collections::HashMap::new);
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
        if let Some(entry) = cache.insert(identity, (Arc::downgrade(&m), reference)) {
            discarded.push(entry);
        }
    }
    drop(discarded);
    Ok(object)
}

/// The module of a Python module object.
pub(crate) fn module_of(obj: &Obj<'_>) -> PyResult<Arc<Module>> {
    match obj.cast::<PyModuleBase>() {
        Ok(m) => Ok(m.get().m.clone()),
        Err(_) => Err(PyTypeError::new_err(format!(
            "{} is not a module",
            obj.repr()?
        ))),
    }
}

/// An element of `module` (the Python object `module_obj`).
pub(crate) fn wrap_elem<'py>(
    module_obj: &Obj<'py>,
    m: &Arc<Module>,
    data: Vector,
) -> PyResult<Obj<'py>> {
    let kind = if m.is_quotient_like() {
        bela_native::ModuleElementKind::Quotient
    } else {
        bela_native::ModuleElementKind::Free
    };
    wrap_elem_kind(module_obj, m, data, kind)
}

pub(crate) fn wrap_elem_kind<'py>(
    module_obj: &Obj<'py>,
    m: &Arc<Module>,
    data: Vector,
    kind: bela_native::ModuleElementKind,
) -> PyResult<Obj<'py>> {
    let py = module_obj.py();
    let classes = py.import("sympy_bela.polys.agca.modules")?;
    let name = if kind == bela_native::ModuleElementKind::Quotient {
        "QuotientModuleElement"
    } else {
        "FreeModuleElement"
    };
    let data = if kind == bela_native::ModuleElementKind::Quotient {
        let inner = m.data_module().expect("quotient data module");
        elem_of(py, inner, data)?
    } else {
        tuple_of(
            py,
            data.iter()
                .map(|c| ring_elem(py, c, &m.ring))
                .collect::<PyResult<_>>()?,
        )?
    };
    classes.getattr(name)?.call1((module_obj, data))
}

/// An element of a module not given as a Python object.
pub(crate) fn elem_of<'py>(py: Python<'py>, m: &Arc<Module>, data: Vector) -> PyResult<Obj<'py>> {
    let obj = wrap_module(py, m.clone())?;
    wrap_elem(&obj, m, data)
}

pub(crate) fn tuple_of<'py>(py: Python<'py>, items: Vec<Obj<'py>>) -> PyResult<Obj<'py>> {
    Ok(PyTuple::new(py, items)?.into_any())
}

/// `repr(M)`.
fn module_repr(m: &Arc<Module>) -> String {
    match &m.kind {
        ModKind::Free(FreeKind::QuotientRing { .. }) => format!("({})**{}", m.ring.name(), m.rank),
        ModKind::Free(_) => format!("{}**{}", m.ring.name(), m.rank),
        ModKind::Sub(s) => {
            let gens: Vec<String> = s.gens.iter().map(|g| elem_repr(&s.container, g)).collect();
            format!("<{}>", gens.join(", "))
        }
        ModKind::Quotient { base, killed } => {
            format!("{}/{}", module_repr(base), module_repr(killed))
        }
    }
}

/// `repr(e)` of an element of `m`.
pub(crate) fn elem_repr(m: &Arc<Module>, v: &Vector) -> String {
    if m.is_quotient_like() {
        let dm = m.data_module().expect("a quotient");
        return format!(
            "{} + {}",
            elem_repr(dm, v),
            module_repr(m.killed_module().expect("a quotient"))
        );
    }
    // `sstr` of the DMPs' expressions, or of the elements.
    let parts: Vec<String> = crate::host_attach(|py| {
        v.iter()
            .map(|x| match m.ring.agca() {
                Some(AgcaRing::Global(_)) | None => elem_str(x, &m.ring),
                Some(_) => to_py(py, x, &m.ring)
                    .and_then(|o| {
                        crate::native::call(py, "sstr", &PyTuple::new(py, [o])?, None)?
                            .bind(py)
                            .extract::<String>()
                    })
                    .unwrap_or_else(|_| elem_str(x, &m.ring)),
            })
            .collect()
    });
    format!("[{}]", parts.join(", "))
}

#[pymethods]
impl PyModuleBase {
    fn is_zero(&self) -> PyResult<bool> {
        Err(pyo3::exceptions::PyNotImplementedError::new_err(()))
    }

    #[getter]
    fn ring<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        wrap_dom(py, self.m.ring.clone())
    }

    #[getter]
    fn rank(&self) -> usize {
        self.m.rank
    }

    #[getter]
    fn gens<'py>(slf: &Bound<'py, Self>) -> PyResult<Obj<'py>> {
        let py = slf.py();
        let m = &slf.get().m;
        let s = m.sub().ok_or_else(|| {
            pyo3::exceptions::PyAttributeError::new_err("the module has no generators")
        })?;
        let c = wrap_module(py, s.container.clone())?;
        let items = s
            .gens
            .iter()
            .map(|g| wrap_elem(&c, &s.container, g.clone()))
            .collect::<PyResult<Vec<_>>>()?;
        tuple_of(py, items)
    }

    #[getter]
    fn container<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        match self.m.sub() {
            Some(s) => wrap_module(py, s.container.clone()),
            None => Err(pyo3::exceptions::PyAttributeError::new_err("container")),
        }
    }

    #[getter]
    fn killed_module<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        match self.m.killed_module() {
            Some(k) => wrap_module(py, k.clone()),
            None => Err(pyo3::exceptions::PyAttributeError::new_err("killed_module")),
        }
    }

    #[getter]
    fn base<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        match &self.m.kind {
            ModKind::Quotient { base, .. } => wrap_module(py, base.clone()),
            ModKind::Sub(s) => match &s.kind {
                SubKind::SubQuotient { base } => wrap_module(py, base.clone()),
                _ => Err(pyo3::exceptions::PyAttributeError::new_err("base")),
            },
            _ => Err(pyo3::exceptions::PyAttributeError::new_err("base")),
        }
    }

    #[getter]
    fn quot<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        match &self.m.kind {
            ModKind::Free(FreeKind::QuotientRing { quot }) => wrap_module(py, quot.clone()),
            ModKind::Sub(s) => match &s.kind {
                SubKind::QuotientRing { quot } => wrap_module(py, quot.clone()),
                _ => Err(pyo3::exceptions::PyAttributeError::new_err("quot")),
            },
            _ => Err(pyo3::exceptions::PyAttributeError::new_err("quot")),
        }
    }

    /// `SubModulePolyRing.order`.
    #[getter]
    fn order<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        match self.m.sub().map(|s| &s.kind) {
            Some(SubKind::PolyRing { order, .. }) => super::module_order::of(py, order),
            _ => Err(pyo3::exceptions::PyAttributeError::new_err("order")),
        }
    }

    #[getter]
    fn dtype<'py>(&self, py: Python<'py>) -> PyResult<Obj<'py>> {
        py.import("sympy_bela.polys.agca.modules")?
            .getattr(if self.m.is_quotient_like() {
                "QuotientModuleElement"
            } else {
                "FreeModuleElement"
            })
    }

    fn __contains__(slf: &Bound<'_, Self>, elem: &Obj<'_>) -> PyResult<bool> {
        slf.call_method1("contains", (elem,))?.is_truthy()
    }

    fn __truediv__<'py>(slf: &Bound<'py, Self>, e: &Obj<'py>) -> PyResult<Obj<'py>> {
        let py = slf.py();
        let o = match e.cast::<PyModuleBase>() {
            Ok(o) => o.get().m.clone(),
            Err(_) => {
                let gens = PyTuple::new(py, e.try_iter()?.collect::<PyResult<Vec<_>>>()?)?;
                let s = slf.call_method("submodule", &gens, None)?;
                module_of(&s)?
            }
        };
        wrap_module(py, slf.get().m.quotient_module(&o).map_err(perr)?)
    }

    fn __eq__(&self, other: &Obj<'_>) -> PyResult<bool> {
        match other.cast::<PyModuleBase>() {
            Ok(o) => self.m.equals(&o.get().m).map_err(perr),
            Err(_) => Ok(false),
        }
    }

    fn __ne__(&self, other: &Obj<'_>) -> PyResult<bool> {
        Ok(!self.__eq__(other)?)
    }

    fn __mul__<'py>(&self, py: Python<'py>, e: &Obj<'py>) -> PyResult<Obj<'py>> {
        let i = if PyIdeal::is_instance(e)? {
            PyIdeal::snapshot(e)?.m.clone()
        } else {
            match convert_py(e, &self.m.ring) {
                Ok(c) => bela_polys::agca::ideal::ideal(&self.m.ring, vec![c]).map_err(perr)?,
                Err(err) if is_coercion(py, &err) => return Ok(py.NotImplemented().into_bound(py)),
                Err(err) => return Err(err),
            }
        };
        wrap_module(py, self.m.multiply_ideal(&i).map_err(perr)?)
    }

    fn __rmul__<'py>(&self, py: Python<'py>, e: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.__mul__(py, e)
    }

    /// `SubModule.__add__`: an element of the quotient by the submodule.
    fn __add__<'py>(&self, py: Python<'py>, oth: &Obj<'py>) -> PyResult<Obj<'py>> {
        let Some(s) = self.m.sub() else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        let q = s.container.quotient_module(&self.m).map_err(perr)?;
        let v = q
            .convert(input(oth, &self.m.ring)?.as_input())
            .map_err(perr)?;
        elem_of(py, &q, v)
    }

    fn __radd__<'py>(&self, py: Python<'py>, oth: &Obj<'py>) -> PyResult<Obj<'py>> {
        self.__add__(py, oth)
    }

    fn __repr__(&self) -> String {
        module_repr(&self.m)
    }
}

/// The Python object of a ring element.
pub(crate) fn ring_elem<'py>(
    py: Python<'py>,
    c: &bela_polys::domain::Coef,
    ring: &Dom,
) -> PyResult<Obj<'py>> {
    match ring {
        Dom::Agca(_) => to_py(py, c, ring),
        _ => crate::polys::conv::coef_out(py, c, ring),
    }
}

#[pymethods]
impl PyFreeModule {
    /// Generate a submodule.
    #[pyo3(signature = (*gens))]
    fn submodule(&self, gens: &Bound<'_, PyTuple>) -> PyResult<()> {
        // Retain the unmigrated abstract interface. Concrete subclasses use
        // their shared descriptors; this base has no successful result.
        let _ = gens;
        Err(pyo3::exceptions::PyNotImplementedError::new_err(()))
    }

    #[new]
    fn new(ring: &Obj<'_>, rank: usize) -> PyResult<PyClassInitializer<Self>> {
        let d = dom_of(ring)?;
        Ok(PyClassInitializer::from(PyModuleBase {
            m: Module::free_plain(&d, rank),
        })
        .add_subclass(PyFreeModule))
    }
}

#[pymethods]
impl PyFreeModulePolyRing {
    #[new]
    fn new(ring: &Obj<'_>, rank: usize) -> PyResult<PyClassInitializer<Self>> {
        let d = dom_of(ring)?;
        let m = Module::free_poly_ring(&d, rank).map_err(perr)?;
        Ok(PyClassInitializer::from(PyModuleBase { m })
            .add_subclass(PyFreeModule)
            .add_subclass(PyFreeModulePolyRing))
    }
}

#[pymethods]
impl PyFreeModuleQuotientRing {
    #[new]
    fn new(ring: &Obj<'_>, rank: usize) -> PyResult<PyClassInitializer<Self>> {
        let d = dom_of(ring)?;
        let m = Module::free_quotient_ring(&d, rank).map_err(perr)?;
        Ok(PyClassInitializer::from(PyModuleBase { m })
            .add_subclass(PyFreeModule)
            .add_subclass(PyFreeModuleQuotientRing))
    }
}

pub fn register(m: &Bound<'_, pyo3::types::PyModule>) -> PyResult<()> {
    m.add_class::<PyModuleBase>()?;
    m.add_class::<PyFreeModule>()?;
    m.add_class::<PyFreeModulePolyRing>()?;
    m.add_class::<PyFreeModuleQuotientRing>()?;
    m.add_class::<PySubModule>()?;
    m.add_class::<PySubModulePolyRing>()?;
    m.add_class::<PySubModuleQuotientRing>()?;
    m.add_class::<PySubQuotientModule>()?;
    m.add_class::<PyQuotientModule>()?;
    Ok(())
}
