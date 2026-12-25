//! Thin field descriptors for engine-owned record views, not mathematics.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};
static GETTER: AtomicUsize = AtomicUsize::new(0);
static SETTER: AtomicUsize = AtomicUsize::new(0);
pub(super) fn remember_getter(py: Python<'_>) {
    let pointer = unsafe {
        pyo3::ffi::PyType_GetSlot(
            py.get_type::<Field>().as_ptr().cast(),
            pyo3::ffi::Py_tp_descr_get,
        )
    };
    GETTER.store(pointer as usize, Ordering::Release);
    let setter = unsafe {
        pyo3::ffi::PyType_GetSlot(
            py.get_type::<Field>().as_ptr().cast(),
            pyo3::ffi::Py_tp_descr_set,
        )
    };
    SETTER.store(setter as usize, Ordering::Release);
}
pub(super) fn default_getter(py: Python<'_>) -> bool {
    let original = GETTER.load(Ordering::Acquire);
    original != 0
        && unsafe {
            pyo3::ffi::PyType_GetSlot(
                py.get_type::<Field>().as_ptr().cast(),
                pyo3::ffi::Py_tp_descr_get,
            ) as usize
                == original
        }
}

struct WriteProof {
    epoch: u64,
    class: Py<PyAny>,
    fields: HashMap<String, Option<Field>>,
}

/// Metadata-only shortcut for the host's ordinary setattr service. The field
/// body still runs, including private-dictionary descriptors and live codecs;
/// only the redundant C -> PyO3 argument trampoline is omitted. No user setter,
/// metaclass, or replacement of the descriptor's __set__ may be bypassed.
pub(super) fn direct_set(
    object: &Bound<'_, PyAny>,
    name: &str,
    value: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let py = object.py();
    let class = object.get_type();
    let standard = || unsafe {
        SETTER.load(Ordering::Acquire) != 0
            && pyo3::ffi::PyType_GetSlot(
                py.get_type::<Field>().as_ptr().cast(),
                pyo3::ffi::Py_tp_descr_set,
            ) as usize
                == SETTER.load(Ordering::Acquire)
            && pyo3::ffi::PyType_GetSlot(class.as_ptr().cast(), pyo3::ffi::Py_tp_setattro)
                == pyo3::ffi::PyObject_GenericSetAttr as *mut std::ffi::c_void
    };
    static CACHE: OnceLock<Mutex<HashMap<usize, WriteProof>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = class.as_ptr() as usize;
    let epoch = super::type_watch::epoch();
    let cached = cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .filter(|proof| proof.epoch == epoch)
        .and_then(|proof| {
            proof
                .fields
                .get(name)
                .map(|field| (proof.class.clone_ref(py), field.clone()))
        });
    if let Some((weak, field)) = cached
        && super::type_watch::weak_matches(weak.bind(py), class.as_any())?
    {
        if let Some(field) = field {
            if !class.get_type().is(py.get_type::<PyType>()) || !standard() {
                return Ok(false);
            }
            field.__set__(object, value)?;
            return Ok(true);
        }
        // This is only an inert decline: ordinary setattr will still select
        // the live setter. Native Field slots are irrelevant to this result.
        return Ok(false);
    }
    if !class.get_type().is(py.get_type::<PyType>()) || !standard() {
        return Ok(false);
    }
    let mro = class.getattr("__mro__")?.cast_into::<PyTuple>()?;
    let watched = mro
        .iter()
        .map(|base| base.cast::<PyType>().is_ok_and(super::type_watch::watch))
        .fold(true, |all, watched| all & watched);
    let epoch = super::type_watch::epoch();
    let field = super::record_profile::lookup(&mro, name)?
        .and_then(|field| field.cast_into::<Field>().ok());
    // Normal lookup re-arms the version tags used by type watcher invalidation.
    let _ = class.getattr("__setattr__")?;
    let weak = unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            pyo3::ffi::PyWeakref_NewRef(class.as_ptr(), std::ptr::null_mut()),
        )?
    };
    if epoch != super::type_watch::epoch() || !standard() {
        return Ok(false);
    }
    if watched {
        let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= 256 {
            cache.clear();
        }
        let entry = cache.entry(key).or_insert_with(|| WriteProof {
            epoch,
            class: weak.clone().unbind(),
            fields: HashMap::new(),
        });
        if entry.epoch != epoch || !entry.class.bind(py).is(&weak) {
            *entry = WriteProof {
                epoch,
                class: weak.unbind(),
                fields: HashMap::new(),
            };
        }
        if entry.fields.len() >= 64 {
            entry.fields.clear();
        }
        entry
            .fields
            .insert(name.into(), field.as_ref().map(|field| field.get().clone()));
    }
    if let Some(field) = field {
        field.get().__set__(object, value)?;
        return Ok(true);
    }
    Ok(false)
}

/// Inspect transport storage without invoking a caller's __getattribute__.
fn dictionary<'py>(instance: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let py = instance.py();
    unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            pyo3::ffi::PyObject_GenericGetAttr(
                instance.as_ptr(),
                pyo3::intern!(py, "__dict__").as_ptr(),
            ),
        )?
    }
    .cast_into::<PyDict>()
    .map_err(Into::into)
}

pub(super) fn storage<'py>(instance: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = instance.py();
    // Private native storage must not appear as an extra public field read to
    // an actual caller __getattribute__ override.
    unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            pyo3::ffi::PyObject_GenericGetAttr(
                instance.as_ptr(),
                pyo3::intern!(py, "_shared_state").as_ptr(),
            ),
        )
    }
}

pub(super) fn read<'py>(instance: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let py = instance.py();
    let record = storage(instance)?;
    if let Ok(record) = record.cast_exact::<super::record::Record>() {
        return record.borrow().get(py, name);
    }
    record.call_method1("get", (name,))
}
/// A non-data descriptor: construct a record once, then let the ordinary
/// instance dictionary supply its cached handle without another Python call.
/// Native exports may already have configuration fields in that dictionary;
/// transfer the complete declared configuration, retaining extra user attrs.
#[pyclass(
    name = "_SharedRecordHandle",
    module = "sympy_bela._sympy_bela",
    frozen
)]
pub(crate) struct Handle {
    kind: String,
    fields: Vec<String>,
}
#[pymethods]
impl Handle {
    #[new]
    fn new(kind: String, fields: Vec<String>) -> Self {
        Self { kind, fields }
    }

    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        instance: Option<&Bound<'py, PyAny>>,
        _owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Some(instance) = instance.filter(|value| !value.is_none()) else {
            return Ok(slf.clone().into_any());
        };
        let py = instance.py();
        let dict = unsafe {
            Bound::from_owned_ptr_or_err(
                py,
                pyo3::ffi::PyObject_GenericGetAttr(
                    instance.as_ptr(),
                    pyo3::intern!(py, "__dict__").as_ptr(),
                ),
            )?
        };
        let dict = dict.cast::<PyDict>()?;
        if let Some(value) = dict.get_item(pyo3::intern!(py, "_shared_state"))? {
            return Ok(value);
        }
        let handle = slf.borrow();
        let pending = dict.get_item(pyo3::intern!(py, "_shared_pending"))?;
        let pending = pending
            .as_ref()
            .map(|value| value.cast::<PyDict>())
            .transpose()?;
        let mut fields = Vec::with_capacity(handle.fields.len());
        for name in &handle.fields {
            if name == "_node" {
                fields.push((name.clone(), instance.clone()));
            } else if let Some(value) = pending
                .map(|items| items.get_item(name))
                .transpose()?
                .flatten()
                .or(dict.get_item(name)?)
            {
                fields.push((name.clone(), value));
            }
        }
        let record = super::record::Record::new(&handle.kind, Some(fields), py)?;
        let record = Bound::new(py, record)?.into_any();
        // Only remove fields after successful encoding; a failed transport
        // must not lose a native export's original configuration.
        for name in &handle.fields {
            if name != "_node" && dict.contains(name)? {
                dict.del_item(name)?;
            }
        }
        if pending.is_some() {
            dict.del_item(pyo3::intern!(py, "_shared_pending"))?;
        }
        dict.set_item(pyo3::intern!(py, "_shared_state"), &record)?;
        Ok(record)
    }
}

#[pyclass(name = "_SharedField", module = "sympy_bela._sympy_bela", frozen)]
#[derive(Clone)]
pub(crate) struct Field {
    pub(super) name: Arc<String>,
    key: Arc<Py<pyo3::types::PyString>>,
    normalize_missing: bool,
    lazy: bool,
}
#[pymethods]
impl Field {
    #[new]
    #[pyo3(signature = (name, normalize_missing=false, lazy=false))]
    fn new(py: Python<'_>, name: String, normalize_missing: bool, lazy: bool) -> Self {
        let key = Arc::new(pyo3::types::PyString::new(py, &name).unbind());
        Self {
            name: Arc::new(name),
            key,
            normalize_missing,
            lazy,
        }
    }
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        instance: Option<&Bound<'py, PyAny>>,
        _owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Some(instance) = instance.filter(|v| !v.is_none()) else {
            return Ok(slf.clone().into_any());
        };
        let field = slf.borrow();
        let result = (|| {
            if field.lazy {
                let dict = dictionary(instance)?;
                if !dict.contains(pyo3::intern!(instance.py(), "_shared_state"))? {
                    let pending = dict.get_item(pyo3::intern!(instance.py(), "_shared_pending"))?;
                    let value = pending
                        .as_ref()
                        .map(|items| {
                            items
                                .cast::<PyDict>()?
                                .get_item(field.key.bind(instance.py()))
                        })
                        .transpose()?
                        .flatten()
                        .or(dict.get_item(field.key.bind(instance.py()))?);
                    let value = value.ok_or_else(|| {
                        pyo3::exceptions::PyAttributeError::new_err(field.name.as_ref().clone())
                    })?;
                    // Mutable containers need their registered native owner
                    // before callers retain an alias for C-side mutation.
                    if !value.is_exact_instance_of::<PyDict>()
                        && !value.is_exact_instance_of::<pyo3::types::PyList>()
                    {
                        return Ok(value);
                    }
                }
            }
            read(instance, &field.name)
        })();
        result.map_err(|error| {
            if field.normalize_missing
                && error.is_instance_of::<pyo3::exceptions::PyAttributeError>(instance.py())
                && error.value(instance.py()).to_string() == field.name.as_str()
            {
                let class = instance
                    .get_type()
                    .name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| "object".into());
                pyo3::exceptions::PyAttributeError::new_err(format!(
                    "'{class}' object has no attribute '{}'",
                    field.name
                ))
            } else {
                error
            }
        })
    }
    fn __set__(&self, instance: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        if self.lazy {
            let dict = dictionary(instance)?;
            if !dict.contains(pyo3::intern!(instance.py(), "_shared_state"))? {
                let key = pyo3::intern!(instance.py(), "_shared_pending");
                let pending = if let Some(pending) = dict.get_item(key)? {
                    pending.cast_into::<PyDict>()?
                } else {
                    let pending = PyDict::new(instance.py());
                    dict.set_item(key, &pending)?;
                    pending
                };
                return pending.set_item(self.key.bind(instance.py()), value);
            }
        }
        let record = storage(instance)?;
        if let Ok(record) = record.cast_exact::<super::record::Record>() {
            return record.borrow().set(self.name.as_ref().clone(), value);
        }
        record.call_method1("set", (self.key.bind(instance.py()), value))?;
        Ok(())
    }
}
