//! SymPy's `Basic` slots `_assumptions`, `_mhash` and `_args` as seen by
//! a subclass that overrides `__setattr__` (G24, contract A7.3e).
//!
//! SymPy's `Basic.__new__(cls, *args)` makes three attribute writes, in
//! this order: `obj._assumptions = cls.default_assumptions`,
//! `obj._mhash = None`, `obj._args = args`. A class whose `__setattr__`
//! is its own sees them (and forwards them to `object.__setattr__` with
//! `super().__setattr__`). bela's node already holds those values, so the
//! base write of a held value is accepted and changes nothing; it never
//! reaches the instance `__dict__` (SymPy keeps them in slots, so `vars`
//! does not show them). Another value goes to the instance `__dict__`
//! when it has one, as a write of an attribute with no slot would, and is
//! otherwise refused as before (a different `_args` would replace the
//! arguments, which an interned node cannot do).

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};

/// The base write `obj.<name> = value` of one of the three slots (`del`
/// stays refused); `held` is whether `value` is what the node already
/// holds.
fn write(
    obj: &Bound<'_, PyAny>,
    name: &str,
    value: &Bound<'_, PyAny>,
    held: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<bool>,
) -> PyResult<()> {
    let py = obj.py();
    let readonly = || {
        PyAttributeError::new_err(format!(
            "attribute '{name}' of 'sympy_bela._sympy_bela.Base' objects is not writable"
        ))
    };
    let dict = instance_dict(obj)?;
    if held(value)? {
        // A held value replaces a different one written earlier.
        if let Some(d) = &dict
            && d.contains(name)?
        {
            d.del_item(name)?;
        }
        return Ok(());
    }
    match dict {
        Some(d) => d.set_item(PyString::new(py, name), value),
        None => Err(readonly()),
    }
}

/// The instance `__dict__`, when its class gives it one.
fn instance_dict<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyDict>>> {
    match obj.getattr(pyo3::intern!(obj.py(), "__dict__")) {
        Ok(d) => Ok(d.cast_into::<PyDict>().ok()),
        Err(e) if e.is_instance_of::<PyAttributeError>(obj.py()) => Ok(None),
        Err(e) => Err(e),
    }
}

/// A value written to the instance `__dict__` by [`write`], if any.
fn written<'py>(obj: &Bound<'py, PyAny>, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
    match instance_dict(obj)? {
        Some(d) => d.get_item(name),
        None => Ok(None),
    }
}

/// `obj._mhash`: None (SymPy's value before the hash is cached), or the
/// value written to the instance `__dict__`.
pub(crate) fn mhash<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    Ok(written(obj, "_mhash")?.unwrap_or_else(|| obj.py().None().into_bound(obj.py())))
}

/// The base write of `obj._mhash`: None is held.
pub(crate) fn set_mhash(obj: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
    write(obj, "_mhash", value, |v| Ok(v.is_none()))
}

/// `obj._assumptions`: the value written to the instance `__dict__`;
/// otherwise unreadable, as before (the node's knowledge base is the
/// engine's).
pub(crate) fn assumptions<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    written(obj, "_assumptions")?.ok_or_else(|| {
        PyAttributeError::new_err(format!(
            "'{}' object has no attribute '_assumptions'",
            obj.get_type()
                .name()
                .map_or_else(|_| "?".into(), |n| n.to_string())
        ))
    })
}

/// The base write of `obj._assumptions`: the class's
/// `default_assumptions` (the very object) is held.
pub(crate) fn set_assumptions(obj: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
    write(obj, "_assumptions", value, |v| {
        Ok(obj
            .get_type()
            .getattr(pyo3::intern!(obj.py(), "default_assumptions"))
            .is_ok_and(|d| d.is(v)))
    })
}

/// The base write of `obj._args`: a tuple equal to the node's `args` is
/// held (the tuple `Basic.__new__` was given, whose items are the
/// arguments or what they convert to).
pub(crate) fn set_args(
    obj: &Bound<'_, PyAny>,
    args: &Bound<'_, PyTuple>,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    write(obj, "_args", value, |v| {
        Ok(v.is(args) || (v.is_instance_of::<PyTuple>() && v.eq(args).unwrap_or(false)))
    })
}

/// `Basic.__new__`'s three source writes through `type(obj).__setattr__`
/// when a class along the MRO overrides it; nothing otherwise (the writes
/// would change nothing).
pub(crate) fn source_writes(
    cls: &Bound<'_, pyo3::types::PyType>,
    obj: &Bound<'_, PyAny>,
    args: &Bound<'_, PyTuple>,
) -> PyResult<()> {
    let py = obj.py();
    let setattr = obj.get_type().getattr(pyo3::intern!(py, "__setattr__"))?;
    if setattr.is(object_setattr(py)?) {
        return Ok(());
    }
    let defaults = cls.getattr(pyo3::intern!(py, "default_assumptions"))?;
    setattr.call1((obj, pyo3::intern!(py, "_assumptions"), defaults))?;
    setattr.call1((obj, pyo3::intern!(py, "_mhash"), py.None()))?;
    setattr.call1((obj, pyo3::intern!(py, "_args"), args))?;
    Ok(())
}

/// `object.__setattr__`.
fn object_setattr(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static SETATTR: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    Ok(SETATTR
        .get_or_try_init(py, || {
            py.get_type::<pyo3::types::PyAny>()
                .getattr("__setattr__")
                .map(Bound::unbind)
        })?
        .bind(py))
}
