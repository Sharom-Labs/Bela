//! Bulk descriptor proofs with optional CPython watcher invalidation.
//! All mathematical behavior remains in native/engine kernels.
use pyo3::{
    prelude::*,
    sync::PyOnceLock,
    types::{PyDict, PyInt, PyTuple, PyType},
};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::{Mutex, OnceLock},
};
use bela_native::record::{Profile, State};
struct Proof {
    epoch: u64,
    weak: Py<PyAny>,
    dictionary: bool,
    fields: Vec<String>,
    integers: Vec<String>,
    methods: Vec<(String, String)>,
}
impl Proof {
    fn matches(&self, profile: &Profile<'_>) -> bool {
        self.fields
            .iter()
            .map(String::as_str)
            .eq(profile.fields.iter().copied())
            && self
                .integers
                .iter()
                .map(String::as_str)
                .eq(profile.integer_fields.iter().copied())
            && self
                .methods
                .iter()
                .map(|(name, op)| (name.as_str(), op.as_str()))
                .eq(profile.methods.iter().copied())
    }
}
fn cache() -> &'static Mutex<HashMap<(usize, u64), Proof>> {
    static CACHE: OnceLock<Mutex<HashMap<(usize, u64), Proof>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}
fn signature(profile: &Profile<'_>) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    profile.fields.hash(&mut hash);
    profile.integer_fields.hash(&mut hash);
    profile.methods.hash(&mut hash);
    hash.finish()
}
/// The actual type MRO, bypassing caller metaclass properties/getters.
pub(super) fn raw_mro<'py>(class: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyTuple>> {
    static GET: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let getter = GET.get_or_try_init(class.py(), || {
        class
            .py()
            .get_type::<PyType>()
            .getattr("__dict__")?
            .get_item("__mro__")?
            .getattr("__get__")
            .map(Bound::unbind)
    })?;
    getter
        .bind(class.py())
        .call1((class,))?
        .cast_into::<PyTuple>()
        .map_err(Into::into)
}

pub(super) fn lookup<'py>(
    mro: &Bound<'py, PyTuple>,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    for base in mro.iter() {
        if let Some(dictionary) = super::type_watch::dictionary(&base) {
            if let Some(value) = dictionary.cast::<PyDict>()?.get_item(name)? {
                return Ok(Some(value));
            }
        } else {
            let dictionary = base.getattr("__dict__")?;
            match dictionary.get_item(name) {
                Ok(value) => return Ok(Some(value)),
                Err(error) if error.is_instance_of::<pyo3::exceptions::PyKeyError>(mro.py()) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(None)
}
fn object_getattribute(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static GET: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    GET.get_or_try_init(py, || {
        py.None()
            .bind(py)
            .get_type()
            .getattr("__mro__")?
            .cast::<PyTuple>()?
            .get_item(1)?
            .getattr("__getattribute__")
            .map(Bound::unbind)
    })
    .map(|value| value.bind(py))
}
fn layout(
    ty: &Bound<'_, PyType>,
    profile: &Profile<'_>,
    object: &Bound<'_, PyAny>,
) -> PyResult<Option<bool>> {
    let py = ty.py();
    if !super::record_field::default_getter(py) || !super::method::default_slots(py) {
        return Ok(None);
    }
    if !ty.get_type().is(py.get_type::<PyType>()) {
        return Ok(None);
    }
    let key = (ty.as_ptr() as usize, signature(profile));
    let epoch = super::type_watch::epoch();
    let previous = cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .filter(|entry| entry.epoch == epoch && entry.matches(profile))
        .map(|entry| (entry.weak.clone_ref(py), entry.dictionary));
    if let Some((weak, dictionary)) = previous {
        if super::type_watch::weak_matches(weak.bind(py), ty.as_any())? {
            return Ok(Some(dictionary));
        }
    }
    let mro = ty.getattr("__mro__")?.cast_into::<PyTuple>()?;
    let mut watched = true;
    for base in mro.iter() {
        watched &= super::type_watch::watch(base.cast::<PyType>()?);
    }
    let epoch = super::type_watch::epoch();
    let default = object_getattribute(py)?;
    if lookup(&mro, "__getattribute__")?.is_none_or(|value| !value.is(default)) {
        return Ok(None);
    }
    for name in profile.fields.iter().chain(profile.integer_fields) {
        let Some(field) = lookup(&mro, name)? else {
            return Ok(None);
        };
        let Ok(field) = field.cast_exact::<super::record_field::Field>() else {
            return Ok(None);
        };
        if field.get().name.as_str() != *name {
            return Ok(None);
        }
    }
    for (name, expected) in profile.methods {
        let Some(member) = lookup(&mro, name)? else {
            return Ok(None);
        };
        if super::method::operation(&member).is_none_or(|operation| operation.name != *expected) {
            return Ok(None);
        }
    }
    let Some(slot) = lookup(&mro, "_shared_state")? else {
        return Ok(None);
    };
    let member_type = py
        .get_type::<PyType>()
        .getattr("__dict__")?
        .get_item("__basicsize__")?
        .get_type();
    if !slot.get_type().is(member_type)
        || slot.getattr("__name__")?.extract::<String>()? != "_shared_state"
    {
        return Ok(None);
    }
    let owner = slot.getattr("__objclass__")?;
    if !mro.iter().any(|base| base.is(&owner)) {
        return Ok(None);
    }
    let dictionary = ty.getattr("__dictoffset__")?.extract::<isize>()? != 0;
    if watched {
        // Arm normal lookup/version tags before any weakref allocation can
        // trigger GC and caller finalizers. The slot has just been proven.
        let _storage = super::record_field::storage(object)?;
        // Builtin weak reference, no replaceable module call or strong class pin.
        let weak = unsafe {
            Bound::from_owned_ptr_or_err(
                py,
                pyo3::ffi::PyWeakref_NewRef(ty.as_ptr(), std::ptr::null_mut()),
            )?
        };
        if super::type_watch::epoch() != epoch {
            return Ok(None);
        }
        let old = cache().lock().unwrap_or_else(|e| e.into_inner()).insert(
            key,
            Proof {
                epoch,
                weak: weak.unbind(),
                dictionary,
                fields: profile
                    .fields
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
                integers: profile
                    .integer_fields
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
                methods: profile
                    .methods
                    .iter()
                    .map(|(name, op)| ((*name).to_owned(), (*op).to_owned()))
                    .collect(),
            },
        );
        drop(old);
    }
    Ok(Some(dictionary))
}
pub(super) fn probe(object: &Bound<'_, PyAny>, profile: &Profile<'_>) -> PyResult<Option<State>> {
    let py = object.py();
    let Some(dictionary) = layout(&object.get_type(), profile, object)? else {
        return Ok(None);
    };
    if dictionary {
        // SAFETY: attached object; native dictionary read bypasses user getters.
        let dictionary = unsafe {
            Bound::from_owned_ptr_or_err(
                py,
                pyo3::ffi::PyObject_GenericGetDict(object.as_ptr(), std::ptr::null_mut()),
            )?
        };
        if !dictionary.cast::<PyDict>()?.is_empty() {
            return Ok(None);
        }
    }
    // GenericGetAttr both bypasses user __getattribute__ and performs a normal
    // CPython type lookup. The latter re-arms watcher notifications after an
    // invalidation (static dict inspection alone does not assign version tags).
    let state_object = super::record_field::storage(object)?;
    let Ok(record) = state_object.cast_exact::<super::record::Record>() else {
        return Ok(None);
    };
    let state = record.borrow().state.clone();
    {
        let guard = state
            .lock()
            .map_err(|_| pyo3::exceptions::PyRuntimeError::new_err("record poisoned"))?;
        for name in profile.integer_fields {
            if !guard
                .fields
                .iter()
                .any(|(key, value)| key == name && matches!(value, bela_native::Value::Int(_)))
            {
                return Ok(None);
            }
            if let Some((_, original)) = guard.origins.iter().find(|(key, _)| key == name) {
                let Some(original) = super::convert::foreign(py, original) else {
                    return Ok(None);
                };
                if original.cast_exact::<PyInt>().is_err() {
                    return Ok(None);
                }
            }
        }
    }
    Ok(Some(state))
}
