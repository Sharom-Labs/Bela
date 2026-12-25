//! `sympy.core.singleton`: `S`, the registry of singletons
//! (`S.Zero`, `S.Pi`, `S.Reals`, ... and `S(x)` as `sympify(x)`), and the
//! work of the `Singleton` metaclass when it creates a class.

use bela_core::Special;
use pyo3::class::gc::{PyTraverseError, PyVisit};
use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PySet, PyString, PyTuple, PyType};

use crate::{Out, ctx};

/// The singleton classes by name (the numbers and Boolean atoms of core,
/// and those other modules add: `Reals`, `IdentityFunction`, ...), whose
/// call gives the instance. Setting an entry (a later module replacing an
/// early class, as `Complexes`) drops `S`'s cached instance of that name.
#[pyclass(extends = PyDict, module = "sympy_bela.core.singleton", name = "_SingletonClasses")]
struct SingletonClasses;

#[pymethods]
impl SingletonClasses {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>) -> Self {
        SingletonClasses
    }

    fn __setitem__(
        slf: &Bound<'_, Self>,
        key: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        slf.as_super().set_item(key, value)?;
        invalidate(slf.py(), key)
    }

    fn __delitem__(slf: &Bound<'_, Self>, key: &Bound<'_, PyAny>) -> PyResult<()> {
        slf.as_super().del_item(key)?;
        invalidate(slf.py(), key)
    }
}

fn singleton_classes(py: Python<'_>) -> &Bound<'_, PyDict> {
    static CELL: PyOnceLock<Py<SingletonClasses>> = PyOnceLock::new();
    CELL.get_or_init(py, || {
        Py::new(py, SingletonClasses).expect("allocating a dict")
    })
    .bind(py)
    .as_super()
}

/// `S`, whose `__dict__` holds the instances it has returned, as SymPy
/// installs them as attributes.
fn registry(py: Python<'_>) -> &Bound<'_, SingletonRegistry> {
    static CELL: PyOnceLock<Py<SingletonRegistry>> = PyOnceLock::new();
    CELL.get_or_init(py, || Py::new(py, SingletonRegistry).expect("allocating S"))
        .bind(py)
}

/// The instances `S` returned, by attribute name (`S.__dict__`).
fn instances(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    Ok(registry(py)
        .getattr(pyo3::intern!(py, "__dict__"))?
        .cast_into()?)
}

/// The attribute names under which `S` caches the singleton `name`.
fn aliases(name: &str) -> &'static [&'static str] {
    match name {
        "BooleanTrue" => &["true"],
        "BooleanFalse" => &["false"],
        _ => &[],
    }
}

/// Drop `S`'s cached instance of the singleton `name` (and its aliases).
fn invalidate(py: Python<'_>, name: &Bound<'_, PyAny>) -> PyResult<()> {
    let cache = instances(py)?;
    cache.del_item(name).ok();
    if let Ok(n) = name.extract::<&str>() {
        for a in aliases(n) {
            cache.del_item(a).ok();
        }
    }
    Ok(())
}

/// The classes created with `metaclass=Singleton`, by name.
fn user_singletons(py: Python<'_>) -> &Bound<'_, PyDict> {
    static CELL: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    CELL.get_or_init(py, || PyDict::new(py).unbind()).bind(py)
}

/// The names of the user singletons accessed through `S` since they were
/// registered.
fn installed(py: Python<'_>) -> &Bound<'_, PySet> {
    static CELL: PyOnceLock<Py<PySet>> = PyOnceLock::new();
    CELL.get_or_init(py, || PySet::empty(py).unwrap().unbind())
        .bind(py)
}

/// The numbers and constants the engine builds itself, by class name.
pub(crate) fn native<'py>(py: Python<'py>, name: &str) -> PyResult<Option<Bound<'py, PyAny>>> {
    let c = ctx();
    let e = match name {
        "Zero" => c.integer(bela_core::Integer::from(0)),
        "One" => c.integer(bela_core::Integer::from(1)),
        "NegativeOne" => c.integer(bela_core::Integer::from(-1)),
        "Half" => c.rational(1, 2).map_err(crate::err)?,
        "true" => c.special(Special::True),
        "false" => c.special(Special::False),
        _ => match Special::ALL.into_iter().find(|s| s.class_name() == name) {
            Some(sp) => c.special(sp),
            None => return Ok(None),
        },
    };
    Ok(Some(Out(e).into_pyobject(py)?))
}

fn not_installed(name: &str) -> PyErr {
    PyAttributeError::new_err(format!(
        "Attribute '{name}' was not installed on SymPy registry S"
    ))
}

/// SymPy's `S`: the singletons as attributes, and `S(x)` as
/// `sympify(x)`. An instance is resolved on first access and then kept
/// in `S.__dict__`. Both cached and uncached reads wait for an ongoing
/// deferred load owned by another thread.
#[pyclass(
    frozen,
    dict,
    module = "sympy_bela.core.singleton",
    name = "SingletonRegistry"
)]
struct SingletonRegistry;

#[pymethods]
impl SingletonRegistry {
    /// `S(a, ...)` is SymPy's `sympify` (the shared native operation).
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Py<PyAny>> {
        crate::native::call(py, "sympify", args, kwargs)
    }

    /// Pickled and copied as `S` itself (the one registry).
    fn __reduce__<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<(Bound<'py, PyAny>, (&'static str, &'static str))> {
        let load = py
            .import("sympy_bela._sympy_bela.naming")?
            .getattr("_load_class")?;
        Ok((load, ("sympy_bela.core.singleton", "S")))
    }

    fn __getattribute__<'py>(
        slf: &Bound<'py, Self>,
        name: &Bound<'py, PyString>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        // The loading thread can cache a singleton (e.g. Reals) before
        // publishing the package. A cache hit skips __getattr__ entirely.
        crate::await_deferred(py)?;
        // SAFETY: both pointers are live Python objects bound to `py`.
        // Generic lookup bypasses this slot but preserves dict/descriptor
        // lookup; PyO3 calls __getattr__ if it raises AttributeError.
        unsafe {
            Bound::from_owned_ptr_or_err(
                py,
                pyo3::ffi::PyObject_GenericGetAttr(slf.as_ptr(), name.as_ptr()),
            )
        }
    }

    /// Reached when the attribute isn't in `S.__dict__` yet: the
    /// singleton's instance, cached there.
    fn __getattr__<'py>(
        slf: &Bound<'py, Self>,
        name: &Bound<'py, PyString>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        // Not a singleton of the rest of `import sympy_bela` while another
        // thread loads it.
        crate::await_deferred(py)?;
        let key = name.to_str()?;
        let canonical = match key {
            "true" => "BooleanTrue",
            "false" => "BooleanFalse",
            k => k,
        };
        let value = if let Some(cls) = singleton_classes(py).get_item(canonical)? {
            cls.call0()?
        } else if let Some(cls) = user_singletons(py).get_item(canonical)? {
            installed(py).add(canonical)?;
            cls.call0()?
        } else if let Some(v) = native(py, key)? {
            v
        } else if crate::load_deferred(py)? {
            // A singleton of the deferred part of `import sympy_bela`.
            return slf.as_any().getattr(name);
        } else {
            return Err(not_installed(key));
        };
        instances(py)?.set_item(name, &value)?;
        Ok(value)
    }

    /// Forget the cached instances (once the classes are registered with
    /// the engine, an instance made earlier may have had a provisional
    /// class).
    fn _clear_cache(&self, py: Python<'_>) -> PyResult<()> {
        instances(py)?.clear();
        Ok(())
    }

    /// Make `S.<name>` the instance of the singleton class `cls` (a class
    /// defined with `metaclass=Singleton`); a class with the same name
    /// replaces the old one.
    fn register(&self, cls: &Bound<'_, PyAny>) -> PyResult<()> {
        let py = cls.py();
        let name = cls.getattr(pyo3::intern!(py, "__name__"))?;
        user_singletons(py).set_item(&name, cls)?;
        installed(py).discard(&name)?;
        invalidate(py, &name)
    }

    /// The registered singleton classes not yet accessed through `S`.
    #[getter]
    fn _classes_to_install<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        crate::load_deferred(py)?;
        let d = PyDict::new(py);
        for (k, v) in user_singletons(py).iter() {
            if !installed(py).contains(&k)? {
                d.set_item(k, v)?;
            }
        }
        Ok(d)
    }

    fn __dir__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        crate::load_deferred(py)?;
        let names = PyList::new(py, singleton_classes(py).keys())?;
        let inst = PyList::new(py, installed(py).iter())?;
        inst.sort()?;
        for n in inst.iter() {
            names.append(n)?;
        }
        names.append("register")?;
        Ok(names)
    }

    fn __repr__(&self) -> &'static str {
        "S"
    }
}

/// A callable returning `value` whatever its arguments: the `__new__`,
/// `__getnewargs__` and `__getstate__` of a singleton class. Its signature
/// is that of SymPy's `lambda <param>: value`.
#[pyclass(frozen)]
struct Constant {
    value: Py<PyAny>,
    param: &'static str,
}

#[pymethods]
impl Constant {
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        // A singleton class owns this callable, whose value owns the class.
        // Make that edge visible so retired classes can be collected.
        visit.call(&self.value)
    }

    /// `(<param>)`, as `inspect.signature` reports for SymPy's lambda.
    #[getter]
    fn __signature__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let parameter = py.import("inspect")?.getattr("Parameter")?;
        let kind = parameter.getattr("POSITIONAL_OR_KEYWORD")?;
        let param = parameter.call1((self.param, kind))?;
        py.import("inspect")?
            .getattr("Signature")?
            .call1((vec![param],))
    }

    #[pyo3(signature = (*_args, **_kwargs))]
    fn __call__(
        &self,
        py: Python<'_>,
        _args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        self.value.clone_ref(py)
    }
}

/// `Singleton.__init__`'s work: the class gets its one instance
/// (`_instance`, which its constructor returns and pickling rebuilds) and
/// is registered on `S`.
#[pyfunction]
fn _singleton_created(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    let obj = super::basic_class(py)?
        .getattr(pyo3::intern!(py, "__new__"))?
        .call1((cls,))?;
    let set = |name: &str, v: Bound<'_, PyAny>| {
        py.get_type::<PyType>()
            .getattr("__setattr__")?
            .call1((cls, name, v))
            .map(drop)
    };
    let constant = |v: Bound<'_, PyAny>, param| -> PyResult<Bound<'_, PyAny>> {
        let value = v.unbind();
        Ok(Bound::new(py, Constant { value, param })?.into_any())
    };
    set("_instance", obj.clone())?;
    set("__new__", constant(obj, "cls")?)?;
    set(
        "__getnewargs__",
        constant(PyTuple::empty(py).into_any(), "obj")?,
    )?;
    set("__getstate__", constant(py.None().into_bound(py), "obj")?)?;
    registry(py).get().register(cls)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add_class::<SingletonRegistry>()?;
    m.add_class::<SingletonClasses>()?;
    m.add("S", registry(py))?;
    m.add("_SINGLETON_CLASSES", singleton_classes(py))?;
    m.add_function(wrap_pyfunction!(_singleton_created, m)?)?;
    Ok(())
}
