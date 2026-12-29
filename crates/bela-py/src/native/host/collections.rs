//! Python collections, iteration and free-group object protocols.

use super::{PyHost, py_err};
use crate::native as adapter;
use crate::native::convert::{foreign, to_py, to_value};
use bela_native::{Host, NativeError, Value};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

pub(super) fn dictionary(
    host: &PyHost<'_>,
    items: Vec<(Value, Value)>,
) -> Result<Value, NativeError> {
    let dictionary = PyDict::new(host.py);
    for (key, value) in items {
        let key = host.obj(&key)?;
        let value = host.obj(&value)?;
        dictionary.set_item(key, value).map_err(py_err)?;
    }
    Ok(adapter::free_groups::raw(dictionary.into_any()))
}

pub(super) fn tuple_value(host: &PyHost<'_>, value: &Value) -> Result<Value, NativeError> {
    let obj = host.obj(value)?;
    if obj.cast_exact::<PyTuple>().is_ok() {
        return Ok(adapter::free_groups::raw(obj));
    }
    host.py
        .import("builtins")
        .and_then(|module| module.getattr("tuple")?.call1((obj,)))
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn tuple_items(host: &PyHost<'_>, value: &Value) -> Result<Vec<Value>, NativeError> {
    let obj = host.obj(value)?;
    let tuple = obj.cast::<PyTuple>().map_err(|e| py_err(e.into()))?;
    Ok(tuple.iter().map(adapter::free_groups::raw).collect())
}

pub(super) fn free_group_class_name(host: &PyHost<'_>, cls: &Value) -> Result<Value, NativeError> {
    if let Value::Class(name) = cls {
        return Ok(Value::Str(name.clone()));
    }
    host.obj(cls)?
        .getattr(pyo3::intern!(host.py, "__name__"))
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn construct_free_group(
    host: &PyHost<'_>,
    _ctx: &bela_native::Ctx<'_>,
    symbols: Value,
) -> Result<Value, NativeError> {
    let module = adapter::free_groups::module(host.py).map_err(py_err)?;
    module
        .getattr(pyo3::intern!(host.py, "FreeGroup"))
        .and_then(|class| {
            class.call1((host.obj(&symbols).map_err(|e| adapter::error(host.py, e))?,))
        })
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn make_free_group(
    host: &PyHost<'_>,
    cls: &Value,
    group: Value,
) -> Result<Value, NativeError> {
    let group = bela_native::free_groups::GROUP
        .retain(&group)
        .expect("selected native free-group factory");
    adapter::free_groups::wrap(host.py, Some(cls), group)
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn free_group_symbols(host: &PyHost<'_>, group: &Value) -> Result<Value, NativeError> {
    host.obj(group)?
        .getattr("symbols")
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

/// The same raw item retention as next_object, using PyIter_Next rather than
/// ordinary attribute lookup. This is the producer used for migrated `for`
/// loops; existing explicit-next consumers keep their original service.
pub(super) fn next_slot_object(
    host: &PyHost<'_>,
    iterator: &Value,
) -> Result<Option<Value>, NativeError> {
    if matches!(iterator, Value::Iter(_)) {
        return bela_native::NativeHost.next_slot_object(iterator);
    }
    let mut iterator = host
        .obj(iterator)?
        .cast_into::<pyo3::types::PyIterator>()
        .map_err(|error| py_err(error.into()))?;
    iterator
        .next()
        .transpose()
        .map(|value| value.map(adapter::free_groups::raw))
        .map_err(py_err)
}

pub(super) fn next_object(
    host: &PyHost<'_>,
    iterator: &Value,
) -> Result<Option<Value>, NativeError> {
    // A native list iterator exports a Python iterator at its current cursor.
    // Re-exporting it for every next() recreates that cursor without advancing
    // the native one. Consume the retained native cell, as next_item does;
    // its yielded Foreign values already preserve runtime object identity.
    if matches!(iterator, Value::Iter(_)) {
        return bela_native::NativeHost.next_object(iterator);
    }
    // Python next()/for use tp_iternext, not an instance attribute lookup.
    // PyIterator also consumes StopIteration without manufacturing a PyErr
    // for the ordinary end of a builtin iterator.
    let mut iterator = host
        .obj(iterator)?
        .cast_into::<pyo3::types::PyIterator>()
        .map_err(|error| py_err(error.into()))?;
    match iterator.next() {
        Some(value) => Ok(Some(adapter::free_groups::raw(value.map_err(py_err)?))),
        None => Ok(None),
    }
}

pub(super) fn free_group_generators(
    host: &PyHost<'_>,
    group: &Value,
) -> Result<Value, NativeError> {
    host.obj(group)?
        .getattr(pyo3::intern!(host.py, "generators"))
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn iter_items(
    host: &PyHost<'_>,
    v: &Value,
    sequence: bool,
) -> Result<Option<Vec<Value>>, NativeError> {
    // A SymPy object that defines `__iter__` (a `GroebnerBasis`) is
    // iterated by Python too.
    let o = match (foreign(host.py, v), v) {
        (Some(o), _) => o,
        (None, Value::Expr(_)) => host.obj(v)?,
        _ => return Ok(None),
    };
    if sequence && !crate::sequence::is_sequence(&o).map_err(py_err)? {
        return Ok(None);
    }
    // Exact tuples have immutable membership and the builtin iteration
    // order. Avoid allocating a Python iterator and growing an unhinted Vec;
    // keep the ordinary per-member codec (including opaque crossing hooks).
    if let Ok(tuple) = o.cast_exact::<PyTuple>() {
        return tuple
            .iter()
            .map(|item| to_value(&item))
            .collect::<PyResult<Vec<_>>>()
            .map(Some)
            .map_err(py_err);
    }
    let it = match o.try_iter() {
        Ok(iterator) => iterator,
        Err(error) if error.is_instance_of::<pyo3::exceptions::PyTypeError>(host.py) => {
            return Ok(None);
        }
        Err(error) => return Err(py_err(error)),
    };
    it.map(|x| x.and_then(|x| to_value(&x)))
        .collect::<PyResult<Vec<_>>>()
        .map(Some)
        .map_err(py_err)
}

pub(super) fn int_defaultdict(
    host: &PyHost<'_>,
    items: Vec<(Value, Value)>,
) -> Result<Value, NativeError> {
    let py = host.py;
    let r = (|| -> PyResult<Bound<'_, PyAny>> {
        let d = PyDict::new(py);
        for (k, v) in items {
            d.set_item(to_py(py, k, None)?, to_py(py, v, None)?)?;
        }
        let int = py.import("builtins")?.getattr("int")?;
        py.import("collections")?
            .getattr("defaultdict")?
            .call1((int, d))
    })();
    r.and_then(|o| to_value(&o)).map_err(py_err)
}

pub(super) fn uint_array(host: &PyHost<'_>, items: Vec<u64>) -> Result<Value, NativeError> {
    let r = crate::ntheory::sieve::uint_array(host.py, &items);
    r.and_then(|o| to_value(&o)).map_err(py_err)
}

pub(super) fn iterator(host: &PyHost<'_>, v: &Value) -> Result<Value, NativeError> {
    let Some(o) = foreign(host.py, v) else {
        return bela_native::NativeHost.iterator(v);
    };
    let it = o.try_iter().map_err(py_err)?;
    Ok(Value::Foreign(std::sync::Arc::new(
        adapter::convert::PyObj(it.into_any().unbind()),
    )))
}

pub(super) fn next_item(host: &PyHost<'_>, it: &Value) -> Result<Option<Value>, NativeError> {
    let Some(o) = foreign(host.py, it) else {
        return bela_native::NativeHost.next_item(it);
    };
    let mut it = o
        .cast_into::<pyo3::types::PyIterator>()
        .map_err(|e| py_err(e.into()))?;
    match it.next() {
        Some(x) => Ok(Some(
            adapter::convert::to_value(&x.map_err(py_err)?).map_err(py_err)?,
        )),
        None => Ok(None),
    }
}

pub(super) fn is_generator(host: &PyHost<'_>, v: &Value) -> bool {
    match foreign(host.py, v) {
        Some(o) => {
            static GENERATOR: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
            GENERATOR
                .get_or_try_init(host.py, || {
                    host.py
                        .import("types")?
                        .getattr("GeneratorType")
                        .map(Bound::unbind)
                })
                .is_ok_and(|t| o.is_instance(t.bind(host.py)).unwrap_or(false))
        }
        None => matches!(v, Value::Iter(_)),
    }
}

pub(super) fn take_items(
    host: &PyHost<'_>,
    v: &Value,
    n: usize,
) -> Result<Option<Vec<Value>>, NativeError> {
    let Some(o) = foreign(host.py, v) else {
        return bela_native::NativeHost.take_items(v, n);
    };
    if !host.is_generator(v) {
        return Ok(None);
    }
    let builtins = host.py.import("builtins").map_err(py_err)?;
    let next = builtins.getattr("next").map_err(py_err)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let x = next.call1((&o,)).map_err(py_err)?;
        out.push(adapter::convert::to_value(&x).map_err(py_err)?);
    }
    Ok(Some(out))
}

pub(super) fn mapping_get(
    host: &PyHost<'_>,
    rule: &Value,
    key: &Value,
) -> Result<Option<Option<Value>>, NativeError> {
    let o = if matches!(rule, Value::Dict(_)) {
        host.obj(rule)?
    } else if let Some(object) = foreign(host.py, rule) {
        object
    } else {
        return Ok(None);
    };
    let Ok(d) = o.cast_exact::<PyDict>() else {
        return Ok(None);
    };
    match d.get_item(host.obj(key)?).map_err(py_err)? {
        Some(v) => Ok(Some(Some(to_value(&v).map_err(py_err)?))),
        None => Ok(Some(None)),
    }
}

pub(super) fn items(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<bela_native::Items>, NativeError> {
    use bela_native::Items;
    use pyo3::types::{PyFrozenSet, PySet};
    let o = host.obj(v)?;
    let py = host.py;
    let list = |it: Bound<'_, PyAny>| -> PyResult<Vec<Value>> {
        it.try_iter()?.map(|x| to_value(&x?)).collect()
    };
    let r = (|| -> PyResult<Option<Items>> {
        if let Ok(d) = o.cast_exact::<PyDict>() {
            let mut kv = Vec::with_capacity(d.len());
            for (k, x) in d.iter() {
                kv.push((to_value(&k)?, to_value(&x)?));
            }
            return Ok(Some(Items::Mapping(kv)));
        }
        if o.is_instance_of::<PySet>() || o.is_instance_of::<PyFrozenSet>() {
            return Ok(Some(Items::Set(list(o.clone())?)));
        }
        // `isinstance(sequence, (Dict, Mapping))`
        if o.is_instance(&crate::core::classes::abc_mapping(py)?)?
            || o.is_instance(&crate::core::classes::dict_(py)?)?
        {
            let items = o.call_method0(pyo3::intern!(py, "items"))?;
            let mut kv = vec![];
            for item in items.try_iter()? {
                let (k, x): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
                kv.push((to_value(&k)?, to_value(&x)?));
            }
            return Ok(Some(Items::Mapping(kv)));
        }
        match o.try_iter() {
            Ok(it) => Ok(Some(Items::Sequence(
                it.map(|x| to_value(&x?)).collect::<PyResult<_>>()?,
            ))),
            Err(e) if e.is_instance_of::<pyo3::exceptions::PyTypeError>(py) => Ok(None),
            Err(e) => Err(e),
        }
    })();
    r.map_err(py_err)
}

/// PyDict storage iteration, as used by the retained typed binding readers.
/// Unlike dict.items(), no cached result tuple keeps a previous value alive.
/// Only primitive reads/increfs occur in the critical section; all caller
/// callbacks and decrefs happen after it has been released.
#[pyfunction]
pub(crate) fn builtin_dict_storage_iterator<'py>(
    py: Python<'py>,
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let dictionary = value.cast::<PyDict>()?;
    let mut used = dictionary.len() as isize;
    let mut remaining = used;
    let mut position = 0isize;
    let dictionary = dictionary.clone().unbind();
    let iterator = Value::iter(move || {
        crate::host_attach(|py| {
            let dictionary = dictionary.bind(py);
            pyo3::sync::critical_section::with_critical_section(dictionary.as_any(), || {
                // Match CPython's dict cursor diagnostics; mutation during a
                // callback is an ordinary runtime error, not an engine panic.
                if dictionary.len() as isize != used {
                    used = -1;
                    return Err(bela_core::Error::Runtime(
                        "dictionary changed size during iteration".into(),
                    )
                    .into());
                }
                if remaining == -1 {
                    used = -1;
                    return Err(bela_core::Error::Runtime(
                        "dictionary keys changed during iteration".into(),
                    )
                    .into());
                }
                let mut key = std::ptr::null_mut();
                let mut value = std::ptr::null_mut();
                // SAFETY: the actual builtin dict is strongly held and its
                // primitive cursor is protected by the dict critical section.
                let found = unsafe {
                    pyo3::ffi::PyDict_Next(dictionary.as_ptr(), &mut position, &mut key, &mut value)
                };
                if found == 0 {
                    return Ok(None);
                }
                remaining -= 1;
                // SAFETY: successful PyDict_Next returns non-null borrowed
                // references, which are increfed before releasing the lock.
                let key = unsafe { Bound::<PyAny>::from_borrowed_ptr(py, key) };
                let value = unsafe { Bound::<PyAny>::from_borrowed_ptr(py, value) };
                Ok(Some(Value::Tuple(vec![
                    adapter::free_groups::raw(key),
                    adapter::free_groups::raw(value),
                ])))
            })
        })
    });
    crate::native::convert::to_py(py, iterator, None)
}
