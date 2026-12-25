//! Composite positive metadata proof for the closed prefix. No source field,
//! binding, value, parent, domain or order instance is retained. Each hit checks
//! every namespace/spec revision, registry identity, registration/type epoch,
//! and the live physical operand classes. Symbol/hash operands remain live.
use super::*;
use crate::native::{dict_watch, host::protocol_modules};
use pyo3::types::{PyModule, PyWeakrefReference};
use std::sync::{Arc, Mutex, OnceLock};

struct Proof {
    epoch: u64,
    registrations: u64,
    registry: dict_watch::Ticket,
    classes: [Py<PyWeakrefReference>; 3],
    element: Py<PyWeakrefReference>,
    namespaces: Vec<(Py<PyWeakrefReference>, protocol_modules::Stamp)>,
}
fn cache() -> &'static Mutex<Option<Arc<Proof>>> {
    static CACHE: OnceLock<Mutex<Option<Arc<Proof>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

// Operation-local namespace handles, never retained in the proof cache. The
// caller is still inside the same callback-free closed assembly window.
pub(super) struct Namespaces<'py> {
    pub element: Bound<'py, PyType>,
    pub rings: Bound<'py, PyModule>,
    pub builtins: Bound<'py, PyModule>,
    _orders: Bound<'py, PyModule>,
}

pub(super) fn matches<'py>(
    py: Python<'py>,
    parent: &Bound<'_, PyAny>,
    domain: &Bound<'_, PyAny>,
    order: &Bound<'_, PyAny>,
) -> Option<Namespaces<'py>> {
    let prior = cache().lock().unwrap_or_else(|e| e.into_inner()).clone();
    let prior = prior?;
    if prior.epoch != adapter::type_watch::epoch()
        || prior.registrations != adapter::classes::epoch()
        || !prior
            .registry
            .matches_pointer(unsafe { pyo3::ffi::PyImport_GetModuleDict() })
    {
        return None;
    }
    for (weak, object) in prior.classes.iter().zip([parent, domain, order]) {
        let class = object.get_type();
        // The ordinary record probes check mutable metaclass slots live. This
        // composite is narrower: only the genuine immutable type metaclass.
        if !class.get_type().is(py.get_type::<PyType>())
            || !protocol_modules::upgrade(weak.bind(py)).is_some_and(|expected| expected.is(&class))
        {
            return None;
        }
    }
    let element = protocol_modules::upgrade(prior.element.bind(py))?
        .cast_into::<PyType>()
        .ok()?;
    if unsafe {
        pyo3::ffi::PyType_GetSlot(element.get_type().as_type_ptr(), pyo3::ffi::Py_tp_call)
            != pyo3::ffi::PyType_GetSlot(
                py.get_type::<PyType>().as_type_ptr(),
                pyo3::ffi::Py_tp_call,
            )
    } {
        return None;
    }
    let namespace = |index: usize| {
        let (weak, stamp) = &prior.namespaces[index];
        let module = protocol_modules::upgrade(weak.bind(py))?
            .cast_into_exact::<PyModule>()
            .ok()?;
        stamp.matches(&module).then_some(module)
    };
    Some(Namespaces {
        element,
        rings: namespace(0)?,
        builtins: namespace(1)?,
        _orders: namespace(2)?,
    })
}

// The order-preparation phase needs only the lex-class protocol and its
// source/builtin namespaces. Check the narrower dependency set, then return
// its operation-local physical namespace; Symbol's negative type test remains
// fresh in the caller. No binding or instance result is memoized here.
pub(in super::super) fn order_namespace<'py>(
    py: Python<'py>,
    order: &Bound<'_, PyAny>,
) -> Option<Bound<'py, PyModule>> {
    let prior = cache().lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    if prior.epoch != adapter::type_watch::epoch()
        || prior.registrations != adapter::classes::epoch()
        || !prior
            .registry
            .matches_pointer(unsafe { pyo3::ffi::PyImport_GetModuleDict() })
        || !adapter::method::default_slots(py)
    {
        return None;
    }
    let class = order.get_type();
    if !class.get_type().is(py.get_type::<PyType>())
        || !protocol_modules::upgrade(prior.classes[2].bind(py))
            .is_some_and(|expected| expected.is(&class))
    {
        return None;
    }
    let namespace = |index: usize| {
        let (weak, stamp) = &prior.namespaces[index];
        let module = protocol_modules::upgrade(weak.bind(py))?
            .cast_into_exact::<PyModule>()
            .ok()?;
        stamp.matches(&module).then_some(module)
    };
    namespace(1)?;
    namespace(2)
}

pub(super) fn remember(
    py: Python<'_>,
    parent: &Bound<'_, PyAny>,
    domain: &Bound<'_, PyAny>,
    order: &Bound<'_, PyAny>,
) -> PyResult<()> {
    // Also certify the builtin tests used by the earlier lex preparation.
    // A replacement may still use the prefix, but cannot seed this witness.
    if !record_protocol::globals(py, "sympy.polys.orderings", &["isinstance", "str"]) {
        return Ok(());
    }
    let epoch = adapter::type_watch::epoch();
    let classes = [parent.get_type(), domain.get_type(), order.get_type()];
    if classes
        .iter()
        .any(|class| !class.get_type().is(py.get_type::<PyType>()))
    {
        return Ok(());
    }
    let Some(element) = adapter::classes::get(py, family::GENERATOR_ELEMENT_PROTOCOL.class.key)?
    else {
        return Ok(());
    };
    let registry = unsafe { Bound::from_borrowed_ptr(py, pyo3::ffi::PyImport_GetModuleDict()) };
    let Some(registry) = dict_watch::ticket(&registry) else {
        return Ok(());
    };
    let mut namespaces = Vec::with_capacity(3);
    for name in [
        "sympy_bela.polys.rings",
        "builtins",
        "sympy_bela.polys.orderings",
    ] {
        let Some(module) = protocol_modules::module(py, name) else {
            return Ok(());
        };
        let Some(stamp) = protocol_modules::Stamp::capture(&module) else {
            return Ok(());
        };
        namespaces.push((PyWeakrefReference::new(&module)?.unbind(), stamp));
    }
    let proof = Proof {
        epoch,
        registrations: adapter::classes::epoch(),
        registry,
        classes: [
            PyWeakrefReference::new(&classes[0])?.unbind(),
            PyWeakrefReference::new(&classes[1])?.unbind(),
            PyWeakrefReference::new(&classes[2])?.unbind(),
        ],
        element: PyWeakrefReference::new(&element)?.unbind(),
        namespaces,
    };
    if adapter::type_watch::epoch() == epoch {
        let retired = cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Arc::new(proof));
        drop(retired);
    }
    Ok(())
}
