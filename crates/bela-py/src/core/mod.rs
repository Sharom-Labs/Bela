//! The bindings of `sympy_bela.core` (`sympy.core`), one extension submodule
//! per SymPy module (`sympy_bela._sympy_bela.core.sympify`, `.sorting`, `.numbers`, `.basic`, ...),
//! which the glue modules `python/sympy_bela/core/<module>.py` re-export.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;

mod add;
mod assumptions_api;
pub(crate) mod basic;
pub(crate) mod boolalg;
pub(crate) mod cache;
mod callables;
pub(crate) mod classes;
mod containers;
mod decorators;
mod dispatchers;
mod evalf;
pub(crate) mod expr;
pub(crate) mod factors;
pub(crate) mod facts;
pub(crate) mod function;
mod intfunc;
mod mul;
mod numbers;
pub(crate) use numbers::{bigint_from_py, exact_integer, exact_word};
mod operations;
mod power;
pub(crate) mod relational;
pub(crate) mod signature;
pub(crate) mod singleton;
pub(crate) mod sorting;
pub(crate) mod symbol;
pub(crate) mod sympify;
mod traversal;

use crate::submodule::add;

/// `sympy_bela.core.<module>.<name>`, imported on first use and cached. The
/// module rather than the package: the package's namespace is filled only
/// once all its modules are loaded.
pub(crate) fn core_attr<'py>(
    py: Python<'py>,
    cell: &'static PyOnceLock<Py<PyAny>>,
    module: &str,
    name: &str,
) -> PyResult<Bound<'py, PyAny>> {
    cell.get_or_try_init(py, || {
        let module = py.import(format!("sympy_bela.core.{module}"))?;
        Ok::<_, PyErr>(module.getattr(name)?.unbind())
    })
    .map(|o| o.bind(py).clone())
}

/// `sympy_bela.core.basic.Basic`.
pub(crate) fn basic_class(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static BASIC: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    core_attr(py, &BASIC, "basic", "Basic")
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let pkg = add(m, "core", |_| Ok(()))?;
    add(&pkg, "core.sympify", sympify::register)?;
    add(&pkg, "core.sorting", sorting::register)?;
    add(&pkg, "core.numbers", numbers::register)?;
    add(&pkg, "core.basic", basic::register)?;
    add(&pkg, "core.symbol", symbol::register)?;
    add(&pkg, "core.boolalg", boolalg::register)?;
    add(&pkg, "core.relational", relational::register)?;
    add(&pkg, "core.expr", expr::register)?;
    add(&pkg, "core.function", function::register)?;
    add(&pkg, "core.intfunc", intfunc::register)?;
    add(&pkg, "core.singleton", singleton::register)?;
    add(&pkg, "core.operations", |m| {
        operations::register(m)?;
        dispatchers::register(m)
    })?;
    add(&pkg, "core.add", add::register)?;
    add(&pkg, "core.mul", mul::register)?;
    add(&pkg, "core.power", power::register)?;
    add(&pkg, "core.traversal", traversal::register)?;
    add(&pkg, "core.decorators", decorators::register)?;
    add(&pkg, "core.cache", cache::register)?;
    add(&pkg, "core.assumptions", assumptions_api::register)?;
    add(&pkg, "core.evalf", evalf::register)?;
    add(&pkg, "core.exprtools", |m| factors::register(m))?;
    add(&pkg, "core.facts", facts::register)?;
    add(&pkg, "core.rules", callables::register_rules)?;
    add(
        &pkg,
        "core.multidimensional",
        callables::register_multidimensional,
    )?;
    add(&pkg, "core.containers", containers::register)?;
    Ok(())
}

/// An optional argument whose omission is told apart from a passed
/// None: SymPy's `deep=True` reads `deep=None` as false, which `Option`
/// (None for both) can't express. Its PyO3 default is `Arg::Omitted`,
/// with the SymPy default spelled out in the `text_signature`.
#[derive(Clone)]
pub(crate) enum Arg<'py> {
    Omitted,
    Given(Bound<'py, PyAny>),
}

impl<'a, 'py> FromPyObject<'a, 'py> for Arg<'py> {
    type Error = PyErr;

    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        Ok(Arg::Given(obj.to_owned()))
    }
}

impl<'py> Arg<'py> {
    /// The value given, else `default()`.
    pub(crate) fn or_else(self, default: impl FnOnce() -> Bound<'py, PyAny>) -> Bound<'py, PyAny> {
        match self {
            Arg::Omitted => default(),
            Arg::Given(v) => v,
        }
    }

    /// The value given (`None` included), if any.
    pub(crate) fn given(self) -> Option<Bound<'py, PyAny>> {
        match self {
            Arg::Omitted => None,
            Arg::Given(v) => Some(v),
        }
    }
}

/// A flag argument read by its truth value, as a Python `if flag:` reads
/// it (`right=1` is true).
#[derive(Clone, Copy)]
pub(crate) struct Truthy(pub(crate) bool);

impl<'a, 'py> FromPyObject<'a, 'py> for Truthy {
    type Error = PyErr;

    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        obj.is_truthy().map(Truthy)
    }
}

/// The keyword `name` of a `**options` dict, if given (SymPy reads
/// `evaluate` and other flags from `**options` rather than naming them).
pub(crate) fn option<'py>(
    options: Option<&Bound<'py, pyo3::types::PyDict>>,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    options.map_or(Ok(None), |o| o.get_item(name))
}

/// An `evaluate=` argument read as SymPy does: None (or absent) for the
/// global setting, else its truth value.
pub(crate) fn evaluate_arg(evaluate: Option<&Bound<'_, PyAny>>) -> PyResult<bool> {
    match evaluate {
        Some(v) if !v.is_none() => v.is_truthy(),
        _ => Ok(crate::evaluating()),
    }
}

/// CPython's `_PyObject_FunctionStr(func)`: how a call's argument errors
/// name the callee.
pub(crate) fn function_str(func: &Bound<'_, PyAny>) -> String {
    let Ok(qualname) = func.getattr("__qualname__").and_then(|q| q.str()) else {
        return format!("{} object", type_name(func));
    };
    match func.getattr("__module__") {
        Ok(m)
            if m.is_instance_of::<pyo3::types::PyString>()
                && !m.eq("builtins").unwrap_or(false) =>
        {
            // bela's functions name SymPy's modules, as its classes do.
            let m = m.to_string();
            let m = m
                .strip_prefix("sympy_bela._sympy_bela.")
                .or_else(|| m.strip_prefix("sympy_bela."))
                .map_or(m.clone(), |rest| format!("sympy.{rest}"));
            format!("{m}.{qualname}()")
        }
        _ => format!("{qualname}()"),
    }
}

/// `type(o).__name__`.
pub(crate) fn type_name(o: &Bound<'_, PyAny>) -> String {
    o.get_type()
        .name()
        .map_or_else(|_| "object".into(), |n| n.to_string())
}
