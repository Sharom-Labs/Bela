//! SymPy's names for bela's classes (`sympy_bela._sympy_bela.naming`).
//!
//! Each `bela` module, once loaded, hands its namespace to
//! [`name_module`]: every SymPy class there gets SymPy's `__module__`, so
//! `type(Integer(1))` is `<class 'sympy.core.numbers.Integer'>`. The
//! registry remembers where bela really has each renamed class, for the
//! code that tells bela's own classes from others ([`module_of`]) and for
//! pickling (`pickle`), which must not look classes up under `sympy`.

mod constructor;
mod homes;
mod pickle;

use crate::attr::AttrExt as _;
pub(crate) use pickle::newobj_ex;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyModule, PyString, PyTuple, PyType, PyWeakrefReference};
use std::sync::atomic::{AtomicBool, Ordering};

/// Weak class keys; values contain strings and ClassRef, never the class.
/// Retiring a renamed class must also retire its cached constructor reductions.
fn origins(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static ORIGINS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    ORIGINS
        .get_or_try_init(py, || {
            py.import("weakref")?
                .getattr("WeakKeyDictionary")?
                .call0()
                .map(Bound::unbind)
        })
        .map(|registry| registry.bind(py))
}

#[inline]
fn origin<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    if !cls.is_instance_of::<PyType>() {
        return Ok(None);
    }
    let py = cls.py();
    // Keep the hot lookup native; WeakKeyDictionary still owns all callback
    // insertion/removal. Neither this data dictionary nor its values own cls.
    static DATA: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    let data = DATA.get_or_try_init(py, || -> PyResult<Py<PyDict>> {
        origins(py)?
            .getattr("data")?
            .cast_into_exact::<PyDict>()
            .map(Bound::unbind)
            .map_err(Into::into)
    })?;
    data.bind(py).get_item(PyWeakrefReference::new(cls)?)
}

/// The immutable pickle reference of a renamed class.
#[inline]
fn class_ref<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    // origin already checks for a type; do not repeat that check for every
    // class-valued reduction argument on this hot path.
    let Some(entry) = origin(cls)? else {
        return Ok(None);
    };
    let entry = entry.cast_into_exact::<PyTuple>()?;
    Ok(Some(entry.get_item(3)?))
}

/// Runtime location of a module named in SymPy source. Deep module
/// implementations retain their canonical homes; the facade has its own.
pub(crate) fn sympy_module_path(module: &str) -> std::borrow::Cow<'_, str> {
    match module.strip_prefix("sympy") {
        Some("") => "sympy_bela.sympy".into(),
        Some(rest) if rest.starts_with('.') => format!("sympy_bela{rest}").into(),
        _ => module.into(),
    }
}

/// The module bela defines `cls` in: its `__module__` before renaming
/// (`""` if it has none). What code telling bela's classes from a user's
/// or real SymPy's must look at.
pub(crate) fn module_of(cls: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Some(entry) = origin(cls)? {
        return entry.cast_into::<PyTuple>()?.get_item(0)?.extract();
    }
    Ok(cls
        .get_attr_opt(pyo3::intern!(cls.py(), "__module__"))?
        .and_then(|m| m.extract::<String>().ok())
        .unwrap_or_default())
}

/// `_bela_module(cls)`: [`module_of`], for the Python glue.
#[pyfunction]
#[pyo3(name = "_bela_module")]
fn bela_module(cls: &Bound<'_, PyAny>) -> PyResult<String> {
    module_of(cls)
}

// CPython saves classes whose metaclass is exactly `type` as globals. The
// normal class reducers cannot change that reference. Under auto, `sympy`
// would resolve and write a name that can select the other engine on load.
static CANONICAL_PICKLE_GLOBALS: AtomicBool = AtomicBool::new(false);

fn canonical_pickle_home(cls: &Bound<'_, PyType>, module: &str, path: &str) -> PyResult<()> {
    let py = cls.py();
    if cls.get_type().is(&py.get_type::<PyType>()) {
        cls.setattr(pyo3::intern!(py, "__module__"), module)?;
        cls.setattr(pyo3::intern!(py, "__qualname__"), path)?;
    }
    Ok(())
}

#[pyfunction]
fn enable_canonical_pickle_globals(py: Python<'_>) -> PyResult<()> {
    CANONICAL_PICKLE_GLOBALS.store(true, Ordering::Relaxed);
    // Core classes are already loaded by the package before auto can run.
    let registry = origins(py)?;
    let classes = py
        .get_type::<PyList>()
        .call1((registry.call_method0("keys")?,))?;
    for cls in classes.try_iter()? {
        let cls = cls?.cast_into::<PyType>()?;
        if let Some(entry) = origin(cls.as_any())? {
            let entry = entry.cast_into_exact::<PyTuple>()?;
            canonical_pickle_home(
                &cls,
                entry.get_item(1)?.extract()?,
                entry.get_item(2)?.extract()?,
            )?;
        }
    }
    Ok(())
}

/// Give `cls`, found as `path` in bela module `found_in`, SymPy's
/// `__module__` (and the classes nested in it), if SymPy has it.
fn rename(cls: &Bound<'_, PyType>, found_in: &str, path: &str) -> PyResult<()> {
    let py = cls.py();
    let Some(module) = cls
        .get_attr_opt(pyo3::intern!(py, "__module__"))?
        .and_then(|m| m.extract::<String>().ok())
    else {
        return Ok(());
    };
    let qualname: String = cls.getattr(pyo3::intern!(py, "__qualname__"))?.extract()?;
    let Some(target) = homes::sympy_module(&module, &qualname, found_in) else {
        return Ok(());
    };
    set_home(cls, &module, &target, found_in, path)?;
    let items = cls
        .getattr(pyo3::intern!(py, "__dict__"))?
        .call_method0(pyo3::intern!(py, "items"))?;
    for item in items.try_iter()? {
        let (key, value): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
        let (Ok(name), Ok(inner)) = (key.extract::<String>(), value.cast::<PyType>()) else {
            continue;
        };
        let nested = inner.getattr(pyo3::intern!(py, "__qualname__"))?;
        let same_module = inner
            .get_attr_opt(pyo3::intern!(py, "__module__"))?
            .is_some_and(|m| m.eq(&module).unwrap_or(false));
        if same_module
            && nested.eq(format!("{qualname}.{name}"))?
            && origin(inner.as_any())?.is_none()
        {
            set_home(inner, &module, &target, found_in, &format!("{path}.{name}"))?;
        }
    }
    Ok(())
}

fn set_home(
    cls: &Bound<'_, PyType>,
    module: &str,
    target: &str,
    found_in: &str,
    path: &str,
) -> PyResult<()> {
    let py = cls.py();
    if cls
        .setattr(pyo3::intern!(py, "__module__"), target)
        .is_err()
    {
        return Ok(()); // an immutable type keeps its name
    }
    // Native heap types start with a qualified C `tp_name`. Setting the
    // existing __name__ through Python's type descriptor also resets that
    // internal name, so generic AttributeError diagnostics use the short
    // class name like SymPy's Python classes. No ABI-dependent field access.
    let name = cls.getattr(pyo3::intern!(py, "__name__"))?;
    cls.setattr(pyo3::intern!(py, "__name__"), name)?;
    let qualname: String = cls.getattr(pyo3::intern!(py, "__qualname__"))?.extract()?;
    if let Some(nested) = homes::sympy_qualname(target, &qualname) {
        cls.setattr(pyo3::intern!(py, "__qualname__"), nested)?;
    }
    origins(py)?.set_item(
        cls,
        (
            module,
            found_in,
            path,
            pickle::reference(py, found_in, path)?,
        ),
    )?;
    pickle::install(cls)?;
    if CANONICAL_PICKLE_GLOBALS.load(Ordering::Relaxed) {
        canonical_pickle_home(cls, found_in, path)?;
    }
    Ok(())
}

/// `name_module(module)`: rename the SymPy classes in `module`'s namespace
/// (see the module docs). Run on each `bela` module once it is loaded.
#[pyfunction]
fn name_module(module: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = module.py();
    let Some(found_in) = module
        .get_attr_opt(pyo3::intern!(py, "__name__"))?
        .and_then(|n| n.extract::<String>().ok())
    else {
        return Ok(());
    };
    let Ok(ns) = module
        .getattr(pyo3::intern!(py, "__dict__"))?
        .cast_into::<PyDict>()
    else {
        return Ok(());
    };
    for (key, value) in ns.copy()?.iter() {
        let (Ok(name), Ok(cls)) = (key.cast::<PyString>(), value.cast::<PyType>()) else {
            continue;
        };
        if origin(cls.as_any())?.is_none() {
            rename(cls, &found_in, name.to_str()?)?;
        }
    }
    crate::sympy_docs::loaded(module, &found_in)
}

/// `document_module(module)`: [`name_module`]'s docstrings, without
/// renaming classes; for the `bela` package itself, which isn't loaded
/// through the naming hook.
#[pyfunction]
fn document_module(module: &Bound<'_, PyAny>) -> PyResult<()> {
    let found_in: String = module
        .getattr(pyo3::intern!(module.py(), "__name__"))?
        .extract()?;
    crate::sympy_docs::loaded(module, &found_in)
}

/// `document_all()`: give every `bela` module loaded, and each loading
/// from now on, SymPy's docstrings (see `crate::sympy_docs`).
#[pyfunction]
fn document_all(py: Python<'_>) -> PyResult<()> {
    crate::sympy_docs::document_all(py)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let naming = crate::submodule::add(m, "naming", |m| {
        m.add_function(wrap_pyfunction!(name_module, m)?)?;
        m.add_function(wrap_pyfunction!(document_module, m)?)?;
        m.add_function(wrap_pyfunction!(document_all, m)?)?;
        m.add("SYMPY_DOCS_VERSION", crate::sympy_docs::SYMPY_VERSION)?;
        m.add_function(wrap_pyfunction!(bela_module, m)?)?;
        pickle::register(m)
    })?;
    // Diagnostics are fixed-size private roots, not public reexports. Install
    // them after submodule::add has finalized the existing __all__ surface.
    naming.add_function(wrap_pyfunction!(enable_canonical_pickle_globals, &naming)?)?;
    naming.setattr("_origins", origins(m.py())?)?;
    naming.setattr("_constructors", pickle::constructors(m.py())?)?;
    Ok(())
}
