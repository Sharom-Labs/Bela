//! Passive module-readiness metadata. Never call a spec/module hook while
//! deciding whether PyImport_GetModule's initialization check can be skipped.
use super::super::{dict_watch, record_profile, type_watch};
use pyo3::{
    ffi,
    prelude::*,
    types::{PyDict, PyModule, PyType, PyWeakrefReference},
};

thread_local! {
    // Key-shape proofs only; no dictionaries, values or lookup results.
    static STRING_KEYS: std::cell::RefCell<hashbrown::HashMap<usize, dict_watch::Ticket>> = Default::default();
}
pub(super) fn string_keys(dictionary: &Bound<'_, PyDict>) -> bool {
    let key = dictionary.as_ptr() as usize;
    if STRING_KEYS.with(|cache| {
        cache
            .borrow()
            .get(&key)
            .is_some_and(|ticket| ticket.matches(dictionary.as_any()))
    }) {
        return true;
    }
    let Some(revision) = dict_watch::ticket(dictionary.as_any()) else {
        return false;
    };
    if !super::transient_string_keyed(dictionary) {
        return false;
    }
    STRING_KEYS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= 1024 {
            cache.clear();
        }
        cache.insert(key, revision);
    });
    true
}
pub(super) struct Ready {
    epoch: u64,
    class: Option<Py<PyWeakrefReference>>, // exact private weak ref, never pins the spec type
}
fn spec<'py>(module: &Bound<'py, PyModule>) -> Option<Bound<'py, PyAny>> {
    if !module.is_exact_instance_of::<PyModule>() {
        return None;
    }
    let dictionary = module.dict();
    if !string_keys(&dictionary) {
        return None;
    }
    dictionary
        .get_item(pyo3::intern!(module.py(), "__spec__"))
        .ok()
        .flatten()
}
fn false_flag(spec: &Bound<'_, PyAny>) -> bool {
    // SAFETY: this is the genuine generic dictionary accessor, not a caller's
    // __dict__ descriptor. Failed metadata eligibility is an inert decline.
    let dictionary = unsafe {
        Bound::from_owned_ptr_or_err(
            spec.py(),
            ffi::PyObject_GenericGetDict(spec.as_ptr(), std::ptr::null_mut()),
        )
    };
    let Ok(dictionary) = dictionary else {
        return false;
    };
    let Ok(dictionary) = dictionary.cast_exact::<PyDict>() else {
        return false;
    };
    if !string_keys(dictionary) {
        return false;
    }
    match dictionary.get_item(pyo3::intern!(spec.py(), "_initializing")) {
        Ok(None) => true,
        Ok(Some(value)) => value.is_none() || value.as_ptr() == unsafe { ffi::Py_False() },
        Err(_) => false,
    }
}
impl Ready {
    pub(super) fn clone_ref(&self, py: Python<'_>) -> Self {
        Self {
            epoch: self.epoch,
            class: self.class.as_ref().map(|class| class.clone_ref(py)),
        }
    }
    pub(super) fn capture(module: &Bound<'_, PyModule>) -> Option<Self> {
        let spec = spec(module)?;
        if spec.is_none() {
            return Some(Self {
                epoch: 0,
                class: None,
            });
        }
        let class = spec.get_type();
        // SAFETY: attached live type and documented getattro slot id.
        if unsafe { ffi::PyType_GetSlot(class.as_type_ptr(), ffi::Py_tp_getattro) }
            != ffi::PyObject_GenericGetAttr as *mut std::ffi::c_void
        {
            return None;
        }
        let mro = record_profile::raw_mro(&class).ok()?;
        if mro
            .iter()
            .any(|base| type_watch::dictionary(&base).is_none())
        {
            return None;
        }
        for base in mro.iter() {
            if !type_watch::watch(base.cast::<PyType>().ok()?) {
                return None;
            }
        }
        let epoch = type_watch::epoch();
        // No class descriptor, no __getattr__ hook, and an inert current flag.
        if record_profile::lookup(&mro, "_initializing")
            .ok()?
            .is_some()
            || !false_flag(&spec)
        {
            return None;
        }
        // Arm type version tags with the proven callback-free attribute read.
        // Missing _initializing is also a normal non-initializing ModuleSpec.
        unsafe {
            let value = ffi::PyObject_GenericGetAttr(
                spec.as_ptr(),
                pyo3::intern!(module.py(), "_initializing").as_ptr(),
            );
            if value.is_null() {
                drop(PyErr::fetch(module.py()));
            } else {
                ffi::Py_DECREF(value);
            }
        }
        let weak = PyWeakrefReference::new(&class).ok()?.unbind();
        if type_watch::epoch() != epoch {
            return None;
        }
        Some(Self {
            epoch,
            class: Some(weak),
        })
    }
    pub(super) fn matches(&self, module: &Bound<'_, PyModule>) -> bool {
        let Some(spec) = spec(module) else {
            return false;
        };
        if spec.is_none() {
            return true;
        }
        if self.epoch != type_watch::epoch() {
            return false;
        }
        let Some(class) = &self.class else {
            return false;
        };
        if !upgrade(class.bind(module.py())).is_some_and(|expected| expected.is(spec.get_type())) {
            return false;
        }
        false_flag(&spec)
    }
}

// Resolve only already-loaded exact modules with inert namespace lookups.
pub(super) fn module<'py>(py: Python<'py>, name: &str) -> Option<Bound<'py, PyModule>> {
    let modules = unsafe { Bound::from_borrowed_ptr(py, ffi::PyImport_GetModuleDict()) };
    let modules = modules.cast_exact::<PyDict>().ok()?;
    if !string_keys(modules) {
        return None;
    }
    modules
        .get_item(name)
        .ok()??
        .cast_into_exact::<PyModule>()
        .ok()
}

/// Metadata fingerprint of a passively proven namespace. No bindings, flag
/// values or mathematical objects are retained; spec/module references are weak.
pub(super) struct Stamp {
    module_revision: dict_watch::Ticket,
    spec: Option<(Py<PyWeakrefReference>, dict_watch::Ticket)>,
    ready: Ready,
}
impl Stamp {
    pub(super) fn capture(module: &Bound<'_, PyModule>) -> Option<Self> {
        let module_revision = dict_watch::ticket(module.dict().as_any())?;
        let object = spec(module)?;
        let dependency = if object.is_none() {
            None
        } else {
            // Ready::capture below first proves this physical generic accessor.
            // Do not read a dictionary from a spec with a customized getter.
            if unsafe { ffi::PyType_GetSlot(object.get_type().as_type_ptr(), ffi::Py_tp_getattro) }
                != ffi::PyObject_GenericGetAttr as *mut std::ffi::c_void
            {
                return None;
            }
            let dict = unsafe {
                Bound::from_owned_ptr_or_err(
                    module.py(),
                    ffi::PyObject_GenericGetDict(object.as_ptr(), std::ptr::null_mut()),
                )
            }
            .ok()?;
            let revision = dict_watch::ticket(&dict)?;
            Some((PyWeakrefReference::new(&object).ok()?.unbind(), revision))
        };
        let ready = Ready::capture(module)?;
        let stamp = Self {
            module_revision,
            spec: dependency,
            ready,
        };
        stamp.matches(module).then_some(stamp)
    }
    pub(super) fn matches(&self, module: &Bound<'_, PyModule>) -> bool {
        if !module.is_exact_instance_of::<PyModule>()
            || !self.module_revision.matches(module.dict().as_any())
        {
            return false;
        }
        let Some((weak, revision)) = &self.spec else {
            return true;
        };
        if self.ready.epoch != type_watch::epoch() {
            return false;
        }
        let Some(object) = upgrade(weak.bind(module.py())) else {
            return false;
        };
        let Some(class) = &self.ready.class else {
            return false;
        };
        if !upgrade(class.bind(module.py())).is_some_and(|expected| expected.is(object.get_type()))
        {
            return false;
        }
        let dictionary = unsafe {
            Bound::from_owned_ptr_or_err(
                module.py(),
                ffi::PyObject_GenericGetDict(object.as_ptr(), std::ptr::null_mut()),
            )
        };
        dictionary
            .ok()
            .is_some_and(|dictionary| revision.matches(&dictionary))
    }
}

/// Use the documented owned-reference API when available. abi3-3.12's generic
/// compatibility shim otherwise repeats weakref type checks in Rust and C.
/// Only private, typed metadata weakrefs enter this helper; no caller hook.
pub(super) fn upgrade<'py>(weak: &Bound<'py, PyWeakrefReference>) -> Option<Bound<'py, PyAny>> {
    use std::{ffi::c_int, sync::OnceLock};
    type Get = unsafe extern "C" fn(*mut ffi::PyObject, *mut *mut ffi::PyObject) -> c_int;
    static GET: OnceLock<Option<Get>> = OnceLock::new();
    let get = GET.get_or_init(|| {
        let library = type_watch::process_library()?;
        // The runtime stays loaded; this signature is documented since 3.13.
        unsafe {
            library
                .get::<Get>(b"PyWeakref_GetRef\0")
                .ok()
                .map(|value| *value)
        }
    });
    let Some(get) = get else {
        return weak.upgrade();
    };
    let mut object = std::ptr::null_mut();
    // SAFETY: attached, live exact weakref; success returns an owned reference.
    match unsafe { get(weak.as_ptr(), &mut object) } {
        0 => None,
        1 => Some(unsafe { Bound::from_owned_ptr(weak.py(), object) }),
        _ => panic!("invalid private metadata weakref"),
    }
}
