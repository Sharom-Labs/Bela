//! `sympy.core.basic`: the generic methods of `Basic` (`subs`, `rewrite`,
//! the `has`/`atoms`/`find` queries, `is_same`) and the registration of
//! user subclasses with their hook dispatch.
//!
//! Each function takes the instance first, as the method it implements;
//! `python/sympy_bela/core/basic.py` binds them to the classes.

use pyo3::prelude::*;
use pyo3::types::PyType;
use bela_core::Expr;

mod class_facts;
mod conveniences;
mod opaque;
pub(crate) use opaque::content_key;
pub(crate) mod pickle;
mod postprocess;
pub(crate) mod query;
mod replace;
mod rewrite;
pub(crate) mod source_slots;
pub(crate) mod subs;

pub(crate) use opaque::{basic_new_from, defines, handle as opaque_handle, is_core, opaque_hook};
pub(crate) use postprocess::{active as postprocess_active, postprocess, postprocess_deep};

use crate::Out;
use crate::wrappers::class_of;

/// The object of a node (its live one, if any).
pub(crate) fn obj<'py>(py: Python<'py>, e: &Expr) -> PyResult<Bound<'py, PyAny>> {
    Out(e.clone()).into_pyobject(py)
}

/// `isinstance(obj, cls)` for the object a node comes back as, without
/// building it.
pub(crate) fn node_isinstance(py: Python<'_>, e: &Expr, cls: &Bound<'_, PyAny>) -> PyResult<bool> {
    class_of(py, e).is_subclass(cls)
}

/// `type(obj) is cls` for the object a node comes back as.
pub(crate) fn node_type_is(py: Python<'_>, e: &Expr, cls: &Bound<'_, PyAny>) -> bool {
    class_of(py, e).is(cls)
}

/// `cls.__dict__`, as `vars(cls)`.
pub(crate) fn vars<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    cls.getattr(pyo3::intern!(cls.py(), "__dict__"))
}

/// Whether `vars(cls)` has `name`.
pub(crate) fn has_own(cls: &Bound<'_, PyAny>, name: &str) -> PyResult<bool> {
    vars(cls)?.contains(name)
}

/// Whether `t` is a class.
pub(crate) fn is_type(t: &Bound<'_, PyAny>) -> bool {
    t.is_instance_of::<PyType>()
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    class_facts::register(m)?;
    conveniences::register(m)?;
    opaque::register(m)?;
    pickle::register(m)?;
    postprocess::register(m)?;
    query::register(m)?;
    replace::register(m)?;
    rewrite::register(m)?;
    Ok(())
}
