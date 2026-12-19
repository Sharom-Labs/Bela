//! Runtime projections of engine-owned parent attributes (no mathematics).
use pyo3::{
    prelude::*,
    types::{PyBool, PyFloat, PyInt, PyString},
};
use bela_native::ops::polys::parents::{self, State};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub fn domain_view<'py>(
    py: Python<'py>,
    domain: &bela_polys::domain::Dom,
) -> PyResult<Bound<'py, PyAny>> {
    use bela_polys::domain::Dom;
    static ZZ: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    static QQ: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    let cached = match domain {
        Dom::ZZ => Some((&ZZ, "ZZ")),
        Dom::QQ => Some((&QQ, "QQ")),
        _ => None,
    };
    if let Some((cache, name)) = cached {
        if let Ok(value) = cache.get_or_try_init(py, || {
            py.import("sympy_bela.polys.domains")
                .and_then(|m| m.getattr(name))
                .map(Bound::unbind)
        }) {
            return Ok(value.bind(py).clone());
        }
    }
    let canonical = match domain {
        Dom::ZZ => Some("ZZ"),
        Dom::QQ => Some("QQ"),
        Dom::ZZ_I => Some("ZZ_I"),
        Dom::QQ_I => Some("QQ_I"),
        Dom::RR(53) => Some("RR"),
        Dom::CC(53) => Some("CC"),
        Dom::EX(_) => Some("EX"),
        Dom::EXRAW(_) => Some("EXRAW"),
        _ => None,
    };
    if let Some(name) = canonical {
        if let Ok(domain) = py
            .import("sympy_bela.polys.domains")
            .and_then(|m| m.getattr(name))
        {
            return Ok(domain);
        }
    }
    crate::polys::conv::dom_to_py(py, domain)
}
pub fn get<'py>(py: Python<'py>, state: &State, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
    let (value, core, field) = {
        let state = state.lock().map_err(|_| {
            pyo3::exceptions::PyRuntimeError::new_err("shared polynomial parent state poisoned")
        })?;
        (
            state
                .attributes
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone()),
            state.core.clone(),
            state.field,
        )
    };
    let value = match value {
        Some(value) => Some(value),
        None => {
            // Existing immutable mathematical views share A6.4 metadata with C.
            // Explicit source fields win; no callbacks run under the state lock.
            let host = crate::native::PyHost::new(py);
            let context = bela_native::Ctx::new(crate::ctx(), &host);
            bela_native::object::value::attribute(
                &context,
                &bela_native::Value::Ring(core, field),
                name,
            )
            .map_err(|error| crate::native::error(py, error))?
        }
    };
    value
        .map(|v| crate::native::convert::to_py(py, v, None))
        .transpose()
}
pub fn set(state: &State, name: String, value: &Bound<'_, PyAny>) -> PyResult<()> {
    let native = if value.is_none()
        || value.is_exact_instance_of::<PyInt>()
        || value.is_exact_instance_of::<PyBool>()
        || value.is_exact_instance_of::<PyString>()
        || value.is_exact_instance_of::<PyFloat>()
    {
        crate::native::convert::to_value(value)?
    } else {
        crate::native::convert::retained_value(value)
    };
    parents::set_attribute(state, name, native).map_err(|e| crate::native::error(value.py(), e))
}
