//! Weak namespace-resolution metadata. Bindings are always read live.
use super::{
    PyHost,
    protocol_modules::{self, Stamp},
};
use pyo3::{
    prelude::*,
    types::{PyDict, PyModule, PyString, PyWeakrefReference},
};
use std::{cell::RefCell, rc::Rc};
struct Entry {
    module: Py<PyWeakrefReference>,
    ready: Stamp,
    registry: crate::native::dict_watch::Ticket,
}
type Cache = RefCell<hashbrown::HashMap<Box<str>, Rc<Entry>>>;
thread_local! {
    static RUNTIME: Cache = Default::default();
    static SOURCE: Cache = Default::default();
}
fn registered<'py>(py: Python<'py>, key: &Bound<'py, PyString>) -> Option<Bound<'py, PyModule>> {
    let modules = unsafe { Bound::from_borrowed_ptr(py, pyo3::ffi::PyImport_GetModuleDict()) };
    let modules = modules.cast_exact::<PyDict>().ok()?;
    if !protocol_modules::string_keys(modules) {
        return None;
    }
    modules
        .get_item(key)
        .ok()??
        .cast_into_exact::<PyModule>()
        .ok()
}
pub(super) fn resolve<'py>(
    host: &PyHost<'py>,
    source: &str,
    translate: bool,
) -> PyResult<Bound<'py, PyModule>> {
    let py = host.python();
    let cache = if translate { &SOURCE } else { &RUNTIME };
    // Release the borrow before every runtime operation, including probes.
    let active = crate::native::dict_watch::initialized();
    let prior = active
        .then(|| cache.with(|cache| cache.borrow().get(source).cloned()))
        .flatten();
    if let Some(entry) = prior {
        let registry = unsafe { pyo3::ffi::PyImport_GetModuleDict() };
        if entry.registry.matches_pointer(registry)
            && let Some(module) = protocol_modules::upgrade(entry.module.bind(py))
            && let Ok(module) = module.cast_into_exact::<PyModule>()
            && entry.ready.matches(&module)
        {
            return Ok(module);
        }
    }
    let runtime = if translate {
        crate::naming::sympy_module_path(source)
    } else {
        source.into()
    };
    let module = host.module_slow(&runtime)?;
    if active
        && module.is_exact_instance_of::<PyModule>()
        && let Some(ready) = Stamp::capture(&module)
        && let Some(registry) = crate::native::dict_watch::ticket(&unsafe {
            Bound::from_borrowed_ptr(py, pyo3::ffi::PyImport_GetModuleDict())
        })
    {
        let weak = PyWeakrefReference::new(&module)?.unbind();
        let key = PyString::new(py, &runtime).unbind();
        if !registered(py, key.bind(py)).is_some_and(|current| current.is(&module)) {
            return Ok(module);
        }
        cache.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 512 {
                cache.clear();
            }
            cache.insert(
                source.into(),
                Rc::new(Entry {
                    module: weak,
                    ready,
                    registry,
                }),
            );
        });
    }
    Ok(module)
}
