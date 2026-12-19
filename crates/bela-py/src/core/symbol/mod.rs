//! `sympy.core.symbol`: the constructors and methods of `Symbol`, `Dummy`
//! and `Wild`, their pickling, and `symbols()`.
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/symbol.py` binds them to the classes.

use pyo3::exceptions::{PyAssertionError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple, PyType};
use bela_core::{Expr, Node};

mod naming;
mod symbols;

use super::basic::opaque_handle;
use super::classes;
use super::core_attr;
use crate::opaque::PyOpaqueClass;
use crate::{Out, ctx, err, require};

/// `sympy_bela.core.facts.InconsistentAssumptions`.
fn inconsistent_assumptions(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    core_attr(py, &CELL, "facts", "InconsistentAssumptions")
}

/// `e`, or SymPy's `InconsistentAssumptions` for contradictory
/// assumptions (`positive=True, negative=True`), which the core reports
/// as a `ValueError`.
pub(crate) fn assumption_error(py: Python<'_>, e: PyErr) -> PyErr {
    if !e.get_type(py).is(py.get_type::<PyValueError>()) {
        return e;
    }
    let msg = e.value(py).to_string();
    if !msg.to_lowercase().contains("inconsistent") {
        return e;
    }
    match inconsistent_assumptions(py).and_then(|c| c.call1((msg,))) {
        Ok(v) => PyErr::from_value(v),
        Err(e) => e,
    }
}

/// `f()`, with contradictory assumptions raised as SymPy's
/// `InconsistentAssumptions`.
pub(crate) fn with_assumptions<T>(py: Python<'_>, f: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    f().map_err(|e| assumption_error(py, e))
}

/// `Symbol(name, **assumptions)`, plain or of the class `cls`.
fn new_symbol<'py>(
    py: Python<'py>,
    cls: Option<&Bound<'py, PyType>>,
    name: &str,
    assumptions: Option<&Bound<'py, PyDict>>,
    name_repr: Option<&str>,
) -> PyResult<Bound<'py, PyAny>> {
    let class = match cls {
        Some(c) => c.name()?.to_string(),
        None => "Symbol".to_string(),
    };
    with_assumptions(py, || {
        let (given, custom) = crate::given_assumptions_custom_of(assumptions, &class)?;
        if cls.is_none() && !custom.is_empty() {
            return Out(ctx()
                .symbol_custom(Some(name), &given, &custom, None)
                .map_err(err)?)
            .into_pyobject(py);
        }
        let given = crate::given_assumptions_of(assumptions, &class)?;
        match cls {
            // SymPy's cached `Symbol.__new__`: a new object after
            // `clear_cache()`.
            None => crate::wrappers::constructed(
                py,
                match name_repr {
                    Some(r) => ctx().symbol_with_name_repr(name, &given, r),
                    None => ctx().symbol_with(name, &given),
                }
                .map_err(err)?,
            ),
            Some(cls) => {
                // A user subclass of `Symbol` that keeps `Symbol.__new__`: a
                // symbol of its own class (registered for its hooks), unequal
                // to the `Symbol` with the same name, as in SymPy.
                let handle = opaque_handle(cls)?;
                let handle = handle.cast::<PyOpaqueClass>()?;
                let e = ctx()
                    .symbol_subclass(name, &given, handle.get().class())
                    .map_err(err)?;
                // SymPy's cached constructor: the same object until
                // `clear_cache()`, a new one, attributes of its own, after.
                let obj = match crate::node_state::cleared_since(&e) {
                    true => {
                        crate::take_callback_error()?;
                        crate::opaque::fresh_object(py, &e)?
                    }
                    false => None,
                };
                let obj = match obj {
                    Some(obj) => obj,
                    None => Out(e.clone()).into_pyobject(py)?,
                };
                if crate::opaque::keeps_instances(&e) {
                    crate::node_state::hold(&obj);
                }
                Ok(obj)
            }
        }
    })
}

/// `Symbol.__new__(cls, name, **assumptions)`.
#[pyfunction]
#[pyo3(signature = (cls, name, **assumptions))]
fn symbol_new<'py>(
    cls: &Bound<'py, PyType>,
    name: &Bound<'py, PyAny>,
    assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let Ok(name_str) = name.extract::<&str>() else {
        return Err(PyTypeError::new_err(format!(
            "name should be a string, not {}",
            name.get_type().repr()?
        )));
    };
    // SymPy keeps a `str` subclass (lark's `Token`) as the name.
    let name_repr = if name.is_exact_instance_of::<pyo3::types::PyString>() {
        None
    } else {
        Some(name.repr()?.to_string())
    };
    let plain = cls.is(classes::symbol(py)?);
    new_symbol(
        py,
        (!plain).then_some(cls),
        name_str,
        assumptions,
        name_repr.as_deref(),
    )
}

/// `Symbol.__xnew__(cls, name, **assumptions)`, SymPy's uncached
/// constructor. Each call on a subclass whose instances hold a `__dict__`
/// makes a new node, so that it keeps its own instance attributes inside
/// expressions, equal (as in SymPy) to the symbols of its class with the
/// same `_hashable_content`. A class with a `_hashable_content` of its own
/// reads attributes set after construction (MatchPy's wildcards, whose
/// copies MatchPy renames): its object's node is made when first used,
/// from the content then. Otherwise it is `Symbol.__new__`.
#[pyfunction]
#[pyo3(signature = (cls, name, **assumptions))]
fn symbol_xnew<'py>(
    cls: &Bound<'py, PyType>,
    name: &Bound<'py, PyAny>,
    assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    static NEXT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    let py = cls.py();
    let has_dict = cls.getattr("__dictoffset__")?.extract::<isize>()? != 0;
    if cls.is(classes::symbol(py)?) || !has_dict {
        return symbol_new(cls, name, assumptions);
    }
    let Ok(name) = name.extract::<&str>() else {
        return symbol_new(cls, name, assumptions);
    };
    let class = cls.name()?.to_string();
    with_assumptions(py, || {
        let given = crate::given_assumptions_of(assumptions, &class)?;
        let handle = opaque_handle(cls)?;
        let handle = handle.cast::<PyOpaqueClass>()?;
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let c = ctx();
        let unique = c
            .tuple(&[c.str_atom("Symbol.__xnew__"), c.integer(n)])
            .map_err(err)?;
        let class = handle.get().class().clone();
        let content = pyo3::intern!(py, "_hashable_content");
        if cls
            .getattr(content)?
            .is(classes::symbol(py)?.getattr(content)?)
        {
            return Out(c
                .symbol_subclass_xnew(name, &given, &class, unique, None)
                .map_err(err)?)
            .into_pyobject(py);
        }
        let name_hint = pyo3::types::PyString::new(py, name).into_any().unbind();
        let (name, cls_obj) = (name.to_string(), cls.clone().unbind());
        let build: crate::wrappers::BuildNode = Box::new(move |owner| {
            crate::host_attach(|py| {
                let spec = XnewSpec {
                    cls: cls_obj.bind(py),
                    name: &name,
                    given: &given,
                    class: &class,
                    unique: &unique,
                };
                spec.build(py, owner)
            })
        });
        let obj =
            crate::wrappers::new_instance_lazy(py, cls, crate::wrappers::LazyExpr::built(build))?;
        let value = obj.cast::<crate::PyExpr>()?.get();
        value.inner.set_owner(&obj);
        let _ = value.args.set(name_hint);
        Ok(obj)
    })
}

/// What `Symbol.__xnew__` was called with, for a class with a
/// `_hashable_content` of its own.
struct XnewSpec<'a, 'py> {
    cls: &'a Bound<'py, PyType>,
    name: &'a str,
    given: &'a [(bela_core::assume::Fact, bool)],
    class: &'a bela_core::opaque::OpaqueClass,
    unique: &'a Expr,
}

impl XnewSpec<'_, '_> {
    /// The node of the object `owner`, equal to the symbols of the class
    /// with its `_hashable_content` now; a node apart from every other if
    /// that content can't be read yet.
    fn build(&self, py: Python<'_>, owner: *mut pyo3::ffi::PyObject) -> Expr {
        let c = ctx();
        let apart = c
            .symbol_subclass_keyed(self.name, self.given, self.class, Some(self.unique.clone()))
            .expect("assumptions checked when the object was made");
        if owner.is_null() {
            return apart;
        }
        // SAFETY: the owner holds the node being built, so it is alive.
        let owner = unsafe { Bound::from_borrowed_ptr(py, owner) };
        let built = || -> PyResult<Expr> {
            let dict = owner.getattr(pyo3::intern!(py, "__dict__"))?;
            // The content is read through another object of the class with
            // the same attributes: the owner's node is not made yet.
            let reader = crate::wrappers::new_instance_raw(py, self.cls, apart.clone())?;
            reader.setattr(pyo3::intern!(py, "__dict__"), &dict)?;
            let content = reader.call_method0(pyo3::intern!(py, "_hashable_content"))?;
            let extra = super::basic::content_key(&content)?;
            let e = c
                .symbol_subclass_xnew(
                    self.name,
                    self.given,
                    self.class,
                    self.unique.clone(),
                    Some(extra),
                )
                .map_err(err)?;
            crate::opaque::keep_instance_dict(&owner, &e)?;
            Ok(e)
        };
        built().unwrap_or_else(|_| {
            let _ = crate::opaque::keep_instance_dict(&owner, &apart);
            apart
        })
    }
}

/// `Dummy.__new__(cls, name=None, dummy_index=None, **assumptions)`.
#[pyfunction]
#[pyo3(signature = (_cls, name=None, dummy_index=None, **assumptions))]
fn dummy_new(
    _cls: &Bound<'_, PyType>,
    name: Option<&str>,
    dummy_index: Option<num_bigint::BigInt>,
    assumptions: Option<&Bound<'_, PyDict>>,
) -> PyResult<Out> {
    if dummy_index.is_some() && name.is_none() {
        return Err(PyAssertionError::new_err(
            "If you specify a dummy_index, you must also provide a name",
        ));
    }
    let class = _cls.name()?.to_string();
    with_assumptions(_cls.py(), || {
        let (given, custom) = crate::given_assumptions_custom_of(assumptions, &class)?;
        ctx()
            .symbol_custom(
                name,
                &given,
                &custom,
                Some(dummy_index.map(bela_core::Integer::from_big)),
            )
            .map(Out)
            .map_err(err)
    })
}

/// `Wild.__new__(cls, name, exclude=(), properties=(), **assumptions)`:
/// the classes in `exclude` reject expressions with an instance of them,
/// the other entries are expressions.
#[pyfunction]
#[pyo3(
    signature = (_cls, name, exclude=crate::core::Arg::Omitted, properties=crate::core::Arg::Omitted, **assumptions),
    text_signature = "(_cls, name, exclude=(), properties=(), **assumptions)"
)]
fn wild_new(
    _cls: &Bound<'_, PyType>,
    name: &str,
    exclude: crate::core::Arg<'_>,
    properties: crate::core::Arg<'_>,
    assumptions: Option<&Bound<'_, PyDict>>,
) -> PyResult<Out> {
    let py = _cls.py();
    let mut exprs = Vec::new();
    let mut types = Vec::new();
    if let crate::core::Arg::Given(exclude) = exclude {
        for x in exclude.try_iter()? {
            let x = x?;
            if x.is_instance_of::<PyType>() {
                types.push(x);
            } else {
                exprs.push(crate::core::sympify::sympify_expr(&x)?);
            }
        }
    }
    let properties = match properties {
        crate::core::Arg::Given(p) => p.try_iter()?.collect::<PyResult<Vec<_>>>()?,
        crate::core::Arg::Omitted => Vec::new(),
    };
    with_assumptions(py, || {
        let given = crate::given_assumptions_of(assumptions, "Wild")?;
        crate::matching::wild(name, &given, exprs, properties, types)
    })
}

/// A Wild's `exclude`: its expressions, then its classes.
#[pyfunction]
fn wild_exclude<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = e.py();
    let (exprs, _, types) = crate::matching::wild_spec(py, &require(e)?).unwrap_or_default();
    let mut items: Vec<Bound<'py, PyAny>> = Vec::with_capacity(exprs.len() + types.len());
    for x in exprs {
        items.push(Out(x).into_pyobject(py)?);
    }
    items.extend(types.into_iter().map(|t| t.into_bound(py)));
    PyTuple::new(py, items)
}

/// A Wild's `properties`.
#[pyfunction]
fn wild_properties<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = e.py();
    let (_, props, _) = crate::matching::wild_spec(py, &require(e)?).unwrap_or_default();
    PyTuple::new(py, props)
}

/// A symbol's assumptions as given, as `_assumptions_orig`.
fn given_dict<'py>(py: Python<'py>, e: &Expr) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    if let Node::Symbol(s) = e.node() {
        for (f, v) in s.given() {
            d.set_item(f.name(), *v)?;
        }
        for (k, v) in s.custom_assumptions() {
            d.set_item(&**k, *v)?;
        }
    }
    Ok(d)
}

fn this_module(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("sympy_bela._sympy_bela.core.symbol")
}

/// `Symbol.__reduce__`: the name and the given assumptions, and the class
/// unless it is `Symbol`.
#[pyfunction]
fn symbol_reduce<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    if let Some(rv) = crate::core::basic::pickle::subclass_newargs(e)? {
        return Ok(rv);
    }
    let py = e.py();
    let s = require(e)?;
    let Node::Symbol(sym) = s.node() else {
        return Err(PyTypeError::new_err("not a symbol"));
    };
    let rebuild = this_module(py)?.getattr("_rebuild_symbol")?;
    let cls = e.get_type();
    let args = PyTuple::new(py, [sym.name()])?;
    let kwargs = given_dict(py, &s)?;
    if !cls.is(classes::symbol(py)?) {
        // Using cls(...) here would rerun __init__ on a cached Symbol.
        return crate::core::basic::pickle::reduce_newobj(cls, args, kwargs, e);
    }
    let args = PyTuple::new(py, [args.get_item(0)?, kwargs.into_any()])?;
    PyTuple::new(py, [rebuild, args.into_any()])
}

/// `Dummy.__reduce__`: the name, the index and the given assumptions.
#[pyfunction]
fn dummy_reduce<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    if let Some(rv) = crate::core::basic::pickle::subclass_newargs(e)? {
        return Ok(rv);
    }
    let py = e.py();
    let s = require(e)?;
    let Node::Symbol(sym) = s.node() else {
        return Err(PyTypeError::new_err("not a symbol"));
    };
    let rebuild = this_module(py)?.getattr("_rebuild_dummy")?;
    let args = (
        sym.name(),
        sym.dummy_index().map(|i| i.to_big()),
        given_dict(py, &s)?,
    )
        .into_pyobject(py)?;
    PyTuple::new(py, [rebuild, args.into_any()])
}

/// `Wild.__reduce__`: the name, `exclude`, `properties` and the given
/// assumptions.
#[pyfunction]
fn wild_reduce<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    if let Some(rv) = crate::core::basic::pickle::subclass_newargs(e)? {
        return Ok(rv);
    }
    let py = e.py();
    let s = require(e)?;
    let Node::Symbol(sym) = s.node() else {
        return Err(PyTypeError::new_err("not a symbol"));
    };
    let rebuild = this_module(py)?.getattr("_rebuild_wild")?;
    let args = (
        sym.name(),
        wild_exclude(e)?,
        wild_properties(e)?,
        given_dict(py, &s)?,
    )
        .into_pyobject(py)?;
    PyTuple::new(py, [rebuild, args.into_any()])
}

/// `Wild.__getnewargs__`: `(name, exclude, properties)`.
#[pyfunction]
fn wild_getnewargs<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = e.py();
    let s = require(e)?;
    let Node::Symbol(sym) = s.node() else {
        return Err(PyTypeError::new_err("not a symbol"));
    };
    (sym.name(), wild_exclude(e)?, wild_properties(e)?).into_pyobject(py)
}

/// Unpickle a `Symbol` (of the class `cls`, if given).
#[pyfunction]
#[pyo3(signature = (name, assumptions, cls=None))]
fn _rebuild_symbol<'py>(
    py: Python<'py>,
    name: &str,
    assumptions: &Bound<'py, PyDict>,
    cls: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let cls = match cls {
        Some(c) if !c.is_none() => c.clone(),
        _ => classes::symbol(py)?,
    };
    cls.call((name,), Some(assumptions))
}

/// Unpickle a `Dummy`.
#[pyfunction]
fn _rebuild_dummy(
    py: Python<'_>,
    name: &str,
    index: Option<num_bigint::BigInt>,
    assumptions: &Bound<'_, PyDict>,
) -> PyResult<Out> {
    with_assumptions(py, || {
        let (given, custom) = crate::given_assumptions_custom_of(Some(assumptions), "Dummy")?;
        ctx()
            .symbol_custom(
                Some(name),
                &given,
                &custom,
                Some(index.map(bela_core::Integer::from_big)),
            )
            .map(Out)
            .map_err(err)
    })
}

/// Unpickle a `Wild`.
#[pyfunction]
fn _rebuild_wild<'py>(
    py: Python<'py>,
    name: &str,
    exclude: &Bound<'py, PyAny>,
    properties: &Bound<'py, PyAny>,
    assumptions: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    core_attr(py, &WILD, "symbol", "Wild")?.call((name, exclude, properties), Some(assumptions))
}

static WILD: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// `Symbol._sanitize(assumptions, obj=None)`: in place, each assumption's
/// value as a bool, None values dropped; commutativity must be True or
/// False.
#[pyfunction]
#[pyo3(signature = (assumptions, obj=None))]
fn _sanitize(assumptions: &Bound<'_, PyDict>, obj: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
    let py = assumptions.py();
    let mapping = crate::native::convert::retained_value(assumptions.as_any());
    let obj = obj
        .map(crate::native::convert::retained_value)
        .unwrap_or(bela_native::Value::None);
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_symbol::sanitize(c, &mapping, &obj)
    })
    .map(drop)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(symbol_new, m)?)?;
    m.add_function(wrap_pyfunction!(symbol_xnew, m)?)?;
    m.add_function(wrap_pyfunction!(dummy_new, m)?)?;
    m.add_function(wrap_pyfunction!(wild_new, m)?)?;
    m.add_function(wrap_pyfunction!(wild_exclude, m)?)?;
    m.add_function(wrap_pyfunction!(wild_properties, m)?)?;
    m.add_function(wrap_pyfunction!(wild_getnewargs, m)?)?;
    m.add_function(wrap_pyfunction!(symbol_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(dummy_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(wild_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(_rebuild_symbol, m)?)?;
    m.add_function(wrap_pyfunction!(_rebuild_dummy, m)?)?;
    m.add_function(wrap_pyfunction!(_rebuild_wild, m)?)?;
    m.add_function(wrap_pyfunction!(_sanitize, m)?)?;
    m.add_function(wrap_pyfunction!(naming::_symbol, m)?)?;
    m.add_function(wrap_pyfunction!(naming::uniquely_named_symbol, m)?)?;
    m.add_function(wrap_pyfunction!(naming::_dummy_count, m)?)?;
    m.add_function(wrap_pyfunction!(naming::_set_dummy_count, m)?)?;
    symbols::register(m)
}
