//! Closed allocation/field protocols, declared by native owners. No family
//! names, mathematical rules, argument policy or instance contents are cached.
use super::{PyHost, protocol_modules as modules};
use crate::native as adapter;
use hashbrown::HashMap;
use pyo3::{
    ffi,
    prelude::*,
    types::{PyAny, PyDict, PyModule, PyType, PyWeakrefReference},
};
use std::{
    rc::Rc,
    sync::{Mutex, OnceLock},
};
use bela_native::object::record_protocol::Protocol;
struct Proof {
    epoch: u64,
    registrations: u64,
    class: Py<PyWeakrefReference>,
}
fn proofs() -> &'static Mutex<HashMap<usize, Proof>> {
    static PROOFS: OnceLock<Mutex<HashMap<usize, Proof>>> = OnceLock::new();
    PROOFS.get_or_init(Default::default)
}
fn builtin<'py>(py: Python<'py>, name: &str) -> Option<Bound<'py, PyType>> {
    match name {
        "dict" => Some(py.get_type::<PyDict>()),
        "object" => Some(py.get_type::<PyAny>()),
        _ => None,
    }
}
pub(super) fn probe(
    host: &PyHost<'_>,
    value: Option<&bela_native::Value>,
    profile: &'static Protocol,
) -> PyResult<bool> {
    let py = host.python();
    let key = profile as *const Protocol as usize;
    let epoch = adapter::type_watch::epoch();
    let prior = proofs()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .filter(|p| p.epoch == epoch && p.registrations == adapter::classes::epoch())
        .map(|p| p.class.clone_ref(py));
    // Registration epochs cover the private class registry. A live weak class
    // at the same epoch is therefore the registered class, not a cached binding
    // from a caller-mutable module. Hold it only for this synchronous probe.
    let prior = prior.and_then(|weak| {
        weak.bind(py)
            .upgrade()
            .and_then(|class| class.cast_into::<PyType>().ok())
    });
    let cached = prior.is_some();
    let class = if let Some(class) = prior {
        class
    } else {
        let Some(class) = adapter::classes::get(py, profile.class.key)? else {
            return Ok(false);
        };
        let Ok(class) = class.cast_into::<PyType>() else {
            return Ok(false);
        };
        class
    };
    if let Some(value) = value {
        let object = host.obj(value).map_err(|e| adapter::error(py, e))?;
        if !object.get_type().is(&class) {
            return Ok(false);
        }
        let dictionary = unsafe {
            Bound::from_owned_ptr_or_err(
                py,
                ffi::PyObject_GenericGetDict(object.as_ptr(), std::ptr::null_mut()),
            )
        }?;
        let dictionary = dictionary.cast::<PyDict>()?;
        // Instance contents are checked afresh below, never cached in Proof.
        // A direct inert scan is cheaper for short-lived assembly records than
        // installing a dictionary watcher (and notifying it on every field
        // subsequently written). Only exact string keys permit inert lookup.
        if !super::transient_string_keyed(dictionary) {
            return Ok(false);
        }
        for name in profile.instance_required {
            if !dictionary.contains(host.name(name))? {
                return Ok(false);
            }
        }
        for name in profile.instance_excludes {
            if dictionary.contains(host.name(name))? {
                return Ok(false);
            }
        }
    }
    // Metaclass and native-method transport slots are independent of the
    // watched instance MRO; keep checking those physical dependencies live.
    unsafe {
        if ffi::PyType_GetSlot(class.get_type().as_type_ptr(), ffi::Py_tp_call)
            != ffi::PyType_GetSlot(py.get_type::<PyType>().as_type_ptr(), ffi::Py_tp_call)
        {
            return Ok(false);
        }
    }
    if !adapter::method::default_slots(py) {
        return Ok(false);
    }
    if cached {
        return Ok(true);
    }
    // The positive proof covers these slots as well as the declared members:
    // their mutation invalidates the armed, watched instance MRO.
    unsafe {
        if ffi::PyType_GetSlot(class.as_type_ptr(), ffi::Py_tp_getattro)
            != ffi::PyObject_GenericGetAttr as *mut std::ffi::c_void
            || ffi::PyType_GetSlot(class.as_type_ptr(), ffi::Py_tp_setattro)
                != ffi::PyObject_GenericSetAttr as *mut std::ffi::c_void
        {
            return Ok(false);
        }
        if profile.super_init == Some("dict")
            && ffi::PyType_GetSlot(class.as_type_ptr(), ffi::Py_tp_new)
                != ffi::PyType_GetSlot(py.get_type::<PyDict>().as_type_ptr(), ffi::Py_tp_new)
        {
            return Ok(false);
        }
    }
    let mro = adapter::record_profile::raw_mro(&class)?;
    if mro
        .iter()
        .any(|base| adapter::type_watch::dictionary(&base).is_none())
    {
        return Ok(false);
    }
    for base in mro.iter() {
        if !adapter::type_watch::watch(base.cast::<PyType>()?) {
            return Ok(false);
        }
    }
    let epoch = adapter::type_watch::epoch();
    for name in profile.none_members {
        if adapter::record_profile::lookup(&mro, name)?.is_none_or(|value| !value.is_none()) {
            return Ok(false);
        }
    }
    for name in profile.forbidden_members {
        if adapter::record_profile::lookup(&mro, name)?.is_some() {
            return Ok(false);
        }
    }
    for name in profile.ordinary_fields {
        if let Some(member) = adapter::record_profile::lookup(&mro, name)? {
            if !unsafe {
                ffi::PyType_GetSlot(member.get_type().as_type_ptr(), ffi::Py_tp_descr_set)
            }
            .is_null()
            {
                return Ok(false);
            }
        }
    }
    for (name, expected) in profile.methods {
        let Some(member) = adapter::record_profile::lookup(&mro, name)? else {
            return Ok(false);
        };
        if adapter::method::operation(&member).is_none_or(|actual| !std::ptr::eq(actual, *expected))
        {
            return Ok(false);
        }
    }
    for (name, expected) in profile.getters {
        let Some(member) = adapter::record_profile::lookup(&mro, name)? else {
            return Ok(false);
        };
        if member.get_type().as_ptr() != std::ptr::addr_of_mut!(ffi::PyProperty_Type).cast() {
            return Ok(false);
        }
        let getter = member.getattr("fget")?;
        if getter.get_type().as_ptr() != std::ptr::addr_of_mut!(ffi::PyCFunction_Type).cast()
            && unsafe { ffi::PyType_GetSlot(getter.get_type().as_type_ptr(), ffi::Py_tp_call) }
                != ffi::PyVectorcall_Call as *mut std::ffi::c_void
        {
            return Ok(false);
        }
        if adapter::native_function(&getter).is_none_or(|actual| !std::ptr::eq(actual, *expected)) {
            return Ok(false);
        }
    }
    for (name, owner) in profile.builtin_members {
        let Some(owner) = builtin(py, owner) else {
            return Ok(false);
        };
        let Some(member) = adapter::record_profile::lookup(&mro, name)? else {
            return Ok(false);
        };
        let owner_mro = adapter::record_profile::raw_mro(&owner)?;
        if adapter::record_profile::lookup(&owner_mro, name)?
            .is_none_or(|expected| !member.is(expected))
        {
            return Ok(false);
        }
    }
    if let Some(owner) = profile.super_init {
        let Some(owner) = builtin(py, owner) else {
            return Ok(false);
        };
        let mut found = None;
        for base in mro.iter().skip(1) {
            let dictionary = adapter::type_watch::dictionary(&base).expect("checked metadata API");
            if let Some(value) = dictionary.cast::<PyDict>()?.get_item("__init__")? {
                found = Some(value);
                break;
            }
        }
        if found.is_none_or(|member| {
            !member.is(owner.getattr("__init__").expect("immutable builtin init"))
        }) {
            return Ok(false);
        }
    }
    // A proven ordinary field read arms version-tag notifications without
    // invoking a data descriptor or caller getattribute hook.
    if let Some(name) = profile.ordinary_fields.first() {
        if let Some(value) = value {
            let object = host.obj(value).map_err(|e| adapter::error(py, e))?;
            unsafe {
                let result =
                    ffi::PyObject_GenericGetAttr(object.as_ptr(), host.name(name).as_ptr());
                if result.is_null() {
                    drop(PyErr::fetch(py));
                } else {
                    ffi::Py_DECREF(result);
                }
            }
        } else {
            // Immutable type's own __mro__ descriptor performs normal lookup
            // on the metaclass, not this class; arm via a private fresh object
            // only when a caller supplies one. Recheck cold otherwise.
            return Ok(true);
        }
    }
    let weak = PyWeakrefReference::new(&class)?.unbind();
    if adapter::type_watch::epoch() != epoch {
        return Ok(false);
    }
    proofs().lock().unwrap_or_else(|e| e.into_inner()).insert(
        key,
        Proof {
            epoch,
            registrations: adapter::classes::epoch(),
            class: weak,
        },
    );
    Ok(true)
}
thread_local! {
    static READY: std::cell::RefCell<HashMap<usize,(Py<PyWeakrefReference>,modules::Ready)>> = Default::default();
}
fn ready(module: &Bound<'_, PyModule>) -> bool {
    let key = module.as_ptr() as usize;
    // Never retain a RefCell borrow over even a passive runtime probe.
    let prior = READY.with(|cache| {
        cache
            .borrow()
            .get(&key)
            .map(|(weak, proof)| (weak.clone_ref(module.py()), proof.clone_ref(module.py())))
    });
    let hit = prior.is_some_and(|(weak, proof)| {
        weak.bind(module.py())
            .upgrade()
            .is_some_and(|value| value.is(module))
            && proof.matches(module)
    });
    if hit {
        return true;
    }
    let Some(proof) = modules::Ready::capture(module) else {
        return false;
    };
    let Ok(weak) = PyWeakrefReference::new(module) else {
        return false;
    };
    READY.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert(key, (weak.unbind(), proof));
    });
    true
}
pub(super) fn globals(
    py: Python<'_>,
    source: &'static str,
    names: &'static [&'static str],
) -> bool {
    let key = (
        source.as_ptr() as usize,
        source.len(),
        names.as_ptr() as usize,
        names.len(),
    );
    let prior = GLOBAL_PROOFS.with(|cache| cache.borrow().get(&key).cloned());
    if prior.is_some_and(|proof| proof.matches(py)) {
        return true;
    }

    let name = source
        .strip_prefix("sympy.")
        .map(|s| format!("sympy_bela.{s}"))
        .unwrap_or_else(|| source.into());
    let Some(module) = modules::module(py, &name) else {
        return false;
    };
    let Some(builtins) = modules::module(py, "builtins") else {
        return false;
    };
    if !ready(&module) || !ready(&builtins) {
        return false;
    }
    let candidate = GlobalProof::capture(&module, &builtins);
    for name in names {
        let value = module
            .dict()
            .get_item(*name)
            .ok()
            .flatten()
            .or_else(|| builtins.dict().get_item(*name).ok().flatten());
        let Some(value) = value else {
            return false;
        };
        let correct = match *name {
            "tuple" => value.is(py.get_type::<pyo3::types::PyTuple>()),
            "range" => value.is(py.get_type::<pyo3::types::PyRange>()),
            "str" => value.is(py.get_type::<pyo3::types::PyString>()),
            "set" => value.is(py.get_type::<pyo3::types::PySet>()),
            "frozenset" => value.is(py.get_type::<pyo3::types::PyFrozenSet>()),
            "super" => value.as_ptr() == std::ptr::addr_of_mut!(ffi::PySuper_Type).cast(),
            "hash" | "isinstance" => {
                value.get_type().as_ptr() == std::ptr::addr_of_mut!(ffi::PyCFunction_Type).cast()
                    && unsafe { ffi::PyCFunction_GetSelf(value.as_ptr()) } == builtins.as_ptr()
                    && value
                        .getattr("__name__")
                        .and_then(|v| v.extract::<String>())
                        .is_ok_and(|n| n == *name)
            }
            _ => {
                module
                    .dict()
                    .get_item(*name)
                    .ok()
                    .flatten()
                    .is_some_and(|binding| binding.is(&value))
                    && adapter::classes::get(py, &format!("{source}.{name}"))
                        .ok()
                        .flatten()
                        .is_some_and(|class| value.is(&class))
            }
        };
        if !correct {
            return false;
        }
    }
    if let Some(candidate) = candidate
        && candidate.matches(py)
        && modules::module(py, &name).is_some_and(|current| current.is(&module))
        && modules::module(py, "builtins").is_some_and(|current| current.is(&builtins))
        && candidate.matches(py)
    {
        GLOBAL_PROOFS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 128 {
                cache.clear();
            }
            cache.insert(key, Rc::new(candidate));
        });
    }
    true
}

// A compiled positive binding proof, not a binding/value cache. Every mutable
// dependency is covered by a lifetime-safe revision ticket or type epoch.
struct NamespaceProof {
    module: Py<PyWeakrefReference>,
    stamp: modules::Stamp,
}
impl NamespaceProof {
    fn capture(module: &Bound<'_, PyModule>) -> Option<Self> {
        Some(Self {
            stamp: modules::Stamp::capture(module)?,
            module: PyWeakrefReference::new(module).ok()?.unbind(),
        })
    }
    fn matches(&self, py: Python<'_>) -> bool {
        let Some(module) = self.module.bind(py).upgrade() else {
            return false;
        };
        module
            .cast_exact::<PyModule>()
            .is_ok_and(|module| self.stamp.matches(module))
    }
}
struct GlobalProof {
    registrations: u64,
    registry: adapter::dict_watch::Ticket,
    source: NamespaceProof,
    builtins: Option<NamespaceProof>,
}
impl GlobalProof {
    fn capture(source: &Bound<'_, PyModule>, builtins: &Bound<'_, PyModule>) -> Option<Self> {
        let registry =
            unsafe { Bound::from_borrowed_ptr(source.py(), ffi::PyImport_GetModuleDict()) };
        Some(Self {
            registrations: adapter::classes::epoch(),
            registry: adapter::dict_watch::ticket(&registry)?,
            source: NamespaceProof::capture(source)?,
            builtins: if source.is(builtins) {
                None
            } else {
                Some(NamespaceProof::capture(builtins)?)
            },
        })
    }
    fn matches(&self, py: Python<'_>) -> bool {
        self.registrations == adapter::classes::epoch()
            && self
                .registry
                .matches_pointer(unsafe { ffi::PyImport_GetModuleDict() })
            && self.source.matches(py)
            && self.builtins.as_ref().is_none_or(|proof| proof.matches(py))
    }
}
type GlobalProofKey = (usize, usize, usize, usize);
thread_local! { static GLOBAL_PROOFS:std::cell::RefCell<HashMap<GlobalProofKey,Rc<GlobalProof>>>=Default::default(); }

pub(super) fn batch(
    host: &PyHost<'_>,
    batch: &bela_native::object::record_protocol::DictBatch<'_>,
) -> PyResult<Option<bela_native::Value>> {
    let py = host.python();
    if batch.method.is_some_and(|method| {
        batch.keys.len() != 1
            || !batch
                .protocol
                .methods
                .iter()
                .any(|(name, _)| *name == method)
    }) {
        return Ok(None);
    }
    if batch.suffixes.iter().any(|(name, values)| {
        values.len() != batch.keys.len() || !batch.protocol.ordinary_fields.contains(name)
    }) || batch
        .fields
        .iter()
        .any(|(name, _)| !batch.protocol.ordinary_fields.contains(name))
    {
        return Ok(None);
    }
    let suffixes = batch
        .suffixes
        .iter()
        .map(|(name, values)| (host.name(name), *values))
        .collect::<Vec<_>>();
    let Some(class) = adapter::classes::get(py, batch.protocol.class.key)? else {
        return Ok(None);
    };
    let class = class.cast::<PyType>()?;
    let fields = batch
        .fields
        .iter()
        .map(|(name, value)| {
            host.obj(value)
                .map(|value| (host.name(name), value))
                .map_err(|e| adapter::error(py, e))
        })
        .collect::<PyResult<Vec<_>>>()?;
    let item = host.obj(batch.item).map_err(|e| adapter::error(py, e))?;
    let empty = pyo3::types::PyTuple::empty(py);
    let mut records = Vec::with_capacity(batch.keys.len());
    for (index, key) in batch.keys.iter().enumerate() {
        // SAFETY: the closed protocol proved the genuine non-null dict_new
        // slot and no user allocator. This API is used only in a closed scope.
        let object = unsafe {
            let slot = ffi::PyType_GetSlot(class.as_type_ptr(), ffi::Py_tp_new);
            let new: unsafe extern "C" fn(
                *mut ffi::PyTypeObject,
                *mut ffi::PyObject,
                *mut ffi::PyObject,
            ) -> *mut ffi::PyObject = std::mem::transmute(slot);
            Bound::from_owned_ptr_or_err(
                py,
                new(class.as_type_ptr(), empty.as_ptr(), std::ptr::null_mut()),
            )?
        };
        for (name, value) in &fields {
            object.setattr(name, value)?;
        }
        if let Some(key) = key {
            let key = pyo3::types::PyTuple::new(py, key.iter().copied())?;
            // Proved builtin dict insertion, independent of Python dispatch.
            object.cast::<PyDict>()?.set_item(key, &item)?;
        }
        for (name, values) in &suffixes {
            let value = host
                .obj(&values[index])
                .map_err(|e| adapter::error(py, e))?;
            object.setattr(name, &value)?;
        }
        records.push(object);
    }
    if let Some(method) = batch.method {
        return Ok(Some(adapter::free_groups::raw(
            records[0].getattr(host.name(method))?,
        )));
    }
    Ok(Some(adapter::free_groups::raw(
        pyo3::types::PyTuple::new(py, records)?.into_any(),
    )))
}
