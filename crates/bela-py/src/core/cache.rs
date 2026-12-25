//! `sympy.core.cache`'s decorators: `cacheit` (a `functools.lru_cache`
//! that calls the function directly for unhashable arguments),
//! `cached_property` and `lazy_function`, and the clearing of every
//! `cacheit` cache.

use crate::attr::AttrExt as _;
use std::sync::Mutex;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyDict, PyString, PyTuple};

/// Every live `cacheit` cache, for `clear_cache`.
static CACHES: Mutex<Vec<Py<PyAny>>> = Mutex::new(Vec::new());

/// A function decorated with `cacheit`.
#[pyclass(
    dict,
    frozen,
    module = "sympy_bela.core.cache",
    name = "cacheit_wrapper"
)]
struct Cached {
    func: Py<PyAny>,
    cfunc: Py<PyAny>,
}

#[pymethods]
impl Cached {
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        match self.cfunc.bind(py).call(args, kwargs) {
            // unhashable arguments: no caching
            Err(e) if e.is_instance_of::<PyTypeError>(py) && unhashable(py, &e)? => {
                self.func.bind(py).call(args, kwargs)
            }
            r => r,
        }
    }

    /// Bound as a method on an instance.
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match obj.filter(|o| !o.is_none()) {
            None => Ok(slf.clone().into_any()),
            Some(o) => slf
                .py()
                .import("types")?
                .getattr("MethodType")?
                .call1((slf, o)),
        }
    }
}

/// Whether a TypeError is `lru_cache`'s `unhashable type: ...`.
fn unhashable(py: Python<'_>, e: &PyErr) -> PyResult<bool> {
    let args = e.value(py).getattr("args")?;
    let args = args.cast::<PyTuple>()?;
    Ok(match args.get_item(0) {
        Ok(a) => a
            .cast::<PyString>()
            .is_ok_and(|s| s.to_str().is_ok_and(|s| s.starts_with("unhashable type:"))),
        Err(_) => false,
    })
}

/// `SYMPY_USE_CACHE` and `SYMPY_CACHE_SIZE`: whether to cache, and the
/// size (None for unbounded).
fn settings() -> PyResult<(bool, Option<usize>)> {
    bela_native::object::memo::Settings::environment()
        .map(|settings| (settings.enabled, settings.maxsize))
        .map_err(pyo3::exceptions::PyRuntimeError::new_err)
}

// `@cacheit`: `func` memoized by a typed `functools.lru_cache`, with its
// name and docstring, `cache_info` and `cache_clear`.
#[doc = ""]
#[pyfunction]
fn cacheit<'py>(func: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = func.py();
    let (use_cache, size) = settings()?;
    if !use_cache {
        return Ok(func.clone());
    }
    let functools = py.import("functools")?;
    let kw = PyDict::new(py);
    kw.set_item("typed", true)?;
    let cfunc = functools
        .getattr("lru_cache")?
        .call((size,), Some(&kw))?
        .call1((func,))?;
    let w = Bound::new(
        py,
        Cached {
            func: func.clone().unbind(),
            cfunc: cfunc.clone().unbind(),
        },
    )?;
    functools.getattr("update_wrapper")?.call1((&w, func))?;
    w.setattr("cache_info", cfunc.getattr("cache_info")?)?;
    w.setattr("cache_clear", cfunc.getattr("cache_clear")?)?;
    CACHES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(w.clone().into_any().unbind());
    Ok(w.into_any())
}

/// Empty every `cacheit` cache (part of `clear_cache()`).
pub(crate) fn clear_cacheit_caches(py: Python<'_>) -> PyResult<()> {
    let caches: Vec<Py<PyAny>> = CACHES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|c| c.clone_ref(py))
        .collect();
    for c in caches {
        c.bind(py).call_method0("cache_clear")?;
    }
    Ok(())
}

// `@cached_property`: a property computing its value once, kept on the
// instance as `__<name>`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__cache__cached_property!()]
#[pyfunction]
fn cached_property<'py>(func: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = func.py();
    let attr = format!("__{}", func.getattr("__name__")?.str()?);
    let func = func.clone().unbind();
    let fget = PyCFunction::new_closure(
        py,
        None,
        None,
        move |args: &Bound<'_, PyTuple>, _kw: Option<&Bound<'_, PyDict>>| -> PyResult<Py<PyAny>> {
            let py = args.py();
            let obj = args.get_item(0)?;
            if let Some(v) = obj.get_attr_opt(attr.as_str())? {
                return Ok(v.unbind());
            }
            let v = func.bind(py).call1((&obj,))?;
            obj.setattr(attr.as_str(), &v)?;
            Ok(v.unbind())
        },
    )?;
    py.import("builtins")?.getattr("property")?.call1((fget,))
}

/// A proxy for a function in a module that is imported on first use.
#[pyclass(frozen, module = "sympy_bela.core.cache", name = "LazyFunction")]
struct LazyFunction {
    module: String,
    name: String,
    func: pyo3::sync::PyOnceLock<Py<PyAny>>,
}

impl LazyFunction {
    fn get<'py>(&self, py: Python<'py>) -> PyResult<&Bound<'py, PyAny>> {
        self.func
            .get_or_try_init(py, || {
                Ok::<_, PyErr>(
                    py.import(self.module.as_str())?
                        .getattr(self.name.as_str())?
                        .unbind(),
                )
            })
            .map(|f| f.bind(py))
    }
}

#[pymethods]
impl LazyFunction {
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.get(args.py())?.call(args, kwargs)
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(self.get(py)?.str()?.to_string())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> String {
        let me = slf.get();
        format!(
            "<LazyFunction object at {:#x}>: wrapping '{}.{}'",
            slf.as_ptr() as usize,
            me.module,
            me.name
        )
    }

    /// The function's docstring, noting the wrapper.
    #[getter]
    fn __doc__(&self, py: Python<'_>) -> PyResult<String> {
        let doc = self.get(py)?.getattr("__doc__")?;
        let doc = if doc.is_none() {
            String::new()
        } else {
            doc.str()?.to_string()
        };
        Ok(format!(
            "{doc}\n\nNote: this is a LazyFunction wrapper of '{}.{}'",
            self.module, self.name
        ))
    }
}

// `lazy_function(module, name)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__cache__lazy_function!()]
#[pyfunction]
fn lazy_function(module: String, name: String) -> LazyFunction {
    LazyFunction {
        module,
        name,
        func: pyo3::sync::PyOnceLock::new(),
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Cached>()?;
    m.add_class::<LazyFunction>()?;
    m.add_function(wrap_pyfunction!(cacheit, m)?)?;
    m.add_function(wrap_pyfunction!(cached_property, m)?)?;
    m.add_function(wrap_pyfunction!(lazy_function, m)?)?;
    Ok(())
}
