//! `sympy.core.relational`: the constructors and methods of `Relational`
//! and its classes (`Eq`, `Ne`, `Lt`, `Le`, `Gt`, `Ge`), the user `is_eq`
//! handlers, and pickling of logic expressions.
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/relational.py` binds them to the
//! classes.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple, PyType};

use super::classes;
use super::core_attr;
use super::sympify::{is_sympify_error, sympify_strict, sympify_value};
use crate::{Out, require};

/// Why only `Eq` and `Ne` take Boolean arguments.
pub(crate) const BOOLEAN_RELATIONAL: &str = "\nA Boolean argument can only be used in Eq and Ne; all other\n\
     relationals expect real expressions.";

/// `_IS_EQ`: `_eval_is_eq` handlers for pairs of user classes (SymPy
/// dispatches `is_eq` on the argument types), by `(lhs class, rhs class)`.
fn is_eq_handlers(py: Python<'_>) -> &Bound<'_, PyDict> {
    static CELL: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    CELL.get_or_init(py, || PyDict::new(py).unbind()).bind(py)
}

/// What user extensions say of `is_eq(lhs, rhs)` (or, with `ge`,
/// `is_ge`): the `_eval_Eq` methods (kept for backwards compatibility),
/// the `_IS_EQ` handlers, then the `_eval_is_eq` (`_eval_is_ge`)
/// implementations registered with `dispatch` (for `is_eq` also with the
/// arguments swapped, when that dispatches elsewhere).
#[pyfunction]
pub(crate) fn _user_relation(
    ge: bool,
    lhs: &Bound<'_, PyAny>,
    rhs: &Bound<'_, PyAny>,
) -> PyResult<Option<bool>> {
    let py = lhs.py();
    let handlers = is_eq_handlers(py);
    let namespace = crate::multipledispatch::core::global_namespace(py);
    // No Value conversions or table bind for the ordinary scalar constructor.
    let builtin = |v: &Bound<'_, PyAny>| {
        v.cast::<crate::PyExpr>()
            .is_ok_and(|v| !matches!(v.get().inner.node(), bela_core::Node::Opaque(..)))
    };
    if (ge || (handlers.is_empty() && builtin(lhs) && builtin(rhs)))
        && namespace
            .get_item(if ge { "_eval_is_ge" } else { "_eval_is_eq" })?
            .is_none()
    {
        return Ok(None);
    }
    let (left, right) = (
        crate::native::convert::retained_value(lhs),
        crate::native::convert::retained_value(rhs),
    );
    let (handlers, namespace) = (
        crate::native::convert::retained_value(handlers.as_any()),
        crate::native::convert::retained_value(namespace.as_any()),
    );
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_relational::user_relation(
            c, ge, &left, &right, &handlers, &namespace,
        )
    })
}

/// `Boolean` but not `Symbol`: an argument only `Eq` and `Ne` accept.
fn nontrivial_bool(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = x.py();
    Ok(x.is_instance(&classes::boolean(py)?)? && !x.is_instance(&classes::symbol(py)?)?)
}

/// The relational or logic function `name(*args)`.
pub(crate) fn logic<'py>(
    py: Python<'py>,
    name: &str,
    args: Vec<Bound<'py, PyAny>>,
    evaluate: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let args = args
        .iter()
        .map(|arg| {
            if arg.is_none() {
                if matches!(name, "And" | "Or") {
                    return Err(super::sympify::sympify_error(py, arg, None));
                }
                if name == "Not" && evaluate {
                    return Err(pyo3::exceptions::PyAttributeError::new_err(
                        "'NoneType' object has no attribute 'is_Not'",
                    ));
                }
            }
            require(arg)
        })
        .collect::<PyResult<Vec<_>>>()?;
    Out(
        bela_native::ops::slim_co2_relational::logic(crate::ctx(), name, args, evaluate)
            .map_err(crate::err)?,
    )
    .into_pyobject(py)
}

/// `Relational.__new__(cls, lhs, rhs, rop=None)`: the class `rop` names
/// (`"=="`, `"<"`, `"ge"`, ...); a subclass's own arguments as given.
#[pyfunction]
#[pyo3(signature = (cls, lhs, rhs, rop=None, **assumptions))]
fn relational_new<'py>(
    cls: &Bound<'py, PyType>,
    lhs: &Bound<'py, PyAny>,
    rhs: &Bound<'py, PyAny>,
    rop: Option<&Bound<'py, PyAny>>,
    assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let relational = core_attr(py, &RELATIONAL, "relational", "Relational")?;
    if !cls.is(&relational) {
        return logic(
            py,
            &cls.name()?.to_cow()?,
            vec![sympify_value(lhs)?, sympify_value(rhs)?],
            false,
        );
    }
    let rop = rop.cloned().unwrap_or_else(|| py.None().into_bound(py));
    let ops = relational.getattr("ValidRelationOperator")?;
    let rel = ops.call_method1("get", (&rop,))?;
    if rel.is_none() {
        return Err(PyValueError::new_err(format!(
            "Invalid relational operator symbol: {}",
            rop.repr()?
        )));
    }
    let eq_ne = PyTuple::new(
        py,
        [
            core_attr(py, &EQUALITY, "relational", "Equality")?,
            core_attr(py, &UNEQUALITY, "relational", "Unequality")?,
        ],
    )?;
    if !rel.cast::<PyType>()?.is_subclass(&eq_ne)?
        && (nontrivial_bool(&sympify_value(lhs)?)? || nontrivial_bool(&sympify_value(rhs)?)?)
    {
        return Err(PyTypeError::new_err(BOOLEAN_RELATIONAL));
    }
    rel.call((lhs, rhs), assumptions)
}

static RELATIONAL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static EQUALITY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static UNEQUALITY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// `Equality.__new__(cls, lhs, rhs, evaluate=None)`: `true` or `false`
/// when it is decided (by a user `is_eq` handler first), else `Eq(lhs,
/// rhs)`.
#[pyfunction]
#[pyo3(signature = (_cls, lhs, rhs, **options))]
fn equality_new<'py>(
    _cls: &Bound<'py, PyAny>,
    lhs: &Bound<'py, PyAny>,
    rhs: &Bound<'py, PyAny>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let flag = super::option(options, "evaluate")?;
    let (left, right) = (sympify_strict(lhs)?, sympify_strict(rhs)?);
    let evaluate = super::evaluate_arg(flag.as_ref())?;
    if evaluate && let Some(value) = _user_relation(false, &left, &right)? {
        return super::classes::s(lhs.py(), if value { "true" } else { "false" });
    }
    logic(lhs.py(), "Equality", vec![left, right], evaluate)
}

/// `Unequality.__new__(cls, lhs, rhs, evaluate=None)`.
#[pyfunction]
#[pyo3(signature = (_cls, lhs, rhs, **options))]
fn unequality_new<'py>(
    _cls: &Bound<'py, PyAny>,
    lhs: &Bound<'py, PyAny>,
    rhs: &Bound<'py, PyAny>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let flag = super::option(options, "evaluate")?;
    let (left, right) = (sympify_strict(lhs)?, sympify_strict(rhs)?);
    let evaluate = super::evaluate_arg(flag.as_ref())?;
    if evaluate && let Some(value) = _user_relation(false, &left, &right)? {
        return super::classes::s(lhs.py(), if value { "false" } else { "true" });
    }
    logic(lhs.py(), "Unequality", vec![left, right], evaluate)
}

/// `_Inequality.__new__(cls, lhs, rhs, evaluate=None)` of `Lt`, `Le`,
/// `Gt` and `Ge`: `NotImplemented` for arguments that don't sympify.
#[pyfunction]
#[pyo3(signature = (cls, lhs, rhs, **options))]
fn inequality_new<'py>(
    cls: &Bound<'py, PyType>,
    lhs: &Bound<'py, PyAny>,
    rhs: &Bound<'py, PyAny>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let flag = super::option(options, "evaluate")?;
    let sides = sympify_strict(lhs).and_then(|left| Ok((left, sympify_strict(rhs)?)));
    let (left, right) = match sides {
        Ok(sides) => sides,
        Err(e) if is_sympify_error(cls.py(), &e)? => {
            return Ok(cls.py().NotImplemented().into_bound(cls.py()));
        }
        Err(e) => return Err(e),
    };
    logic(
        cls.py(),
        &cls.name()?.to_cow()?,
        vec![left, right],
        super::evaluate_arg(flag.as_ref())?,
    )
}

/// `bool(rel)`: a relation has no truth value.
#[pyfunction]
fn relational_bool(e: &Bound<'_, PyAny>) -> PyResult<bool> {
    call(e.py(), "Relational.__bool__", [e.clone()], None)?.extract()
}

/// `__reduce__` of a relational or logic function: its class name and
/// arguments.
#[pyfunction]
fn logic_reduce<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = e.py();
    let rebuild = py
        .import("sympy_bela._sympy_bela.core.relational")?
        .getattr("_rebuild_logic")?;
    let args = (e.get_type().name()?, e.getattr(pyo3::intern!(py, "args"))?).into_pyobject(py)?;
    PyTuple::new(py, [rebuild, args.into_any()])
}

/// Unpickle a relational or logic function.
#[pyfunction]
fn _rebuild_logic(name: &str, args: &Bound<'_, PyAny>) -> PyResult<Out> {
    crate::logic(name, args, false)
}

/// `Eq(L, R).rewrite(Add)`: `L - R` (deprecated in SymPy 1.13).
#[pyfunction]
#[pyo3(signature = (_e, l, r, evaluate=Some(true), **_kwargs))]
fn rewrite_as_add<'py>(
    _e: &Bound<'py, PyAny>,
    l: &Bound<'py, PyAny>,
    r: &Bound<'py, PyAny>,
    evaluate: Option<bool>,
    _kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    call(
        l.py(),
        "Equality._eval_rewrite_as_Add",
        [
            _e.clone(),
            l.clone(),
            r.clone(),
            evaluate.into_pyobject(l.py())?.into_any(),
        ],
        _kwargs,
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("_IS_EQ", is_eq_handlers(m.py()))?;
    m.add_function(wrap_pyfunction!(_user_relation, m)?)?;
    m.add("_BOOLEAN_RELATIONAL", BOOLEAN_RELATIONAL)?;
    m.add_function(wrap_pyfunction!(relational_new, m)?)?;
    m.add_function(wrap_pyfunction!(equality_new, m)?)?;
    m.add_function(wrap_pyfunction!(unequality_new, m)?)?;
    m.add_function(wrap_pyfunction!(inequality_new, m)?)?;
    m.add_function(wrap_pyfunction!(relational_bool, m)?)?;
    m.add_function(wrap_pyfunction!(logic_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(_rebuild_logic, m)?)?;
    m.add_function(wrap_pyfunction!(rewrite_as_add, m)?)?;
    Ok(())
}

fn call<'py>(
    py: Python<'py>,
    name: &str,
    args: impl IntoIterator<Item = Bound<'py, PyAny>>,
    kw: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(py, name, args, kw)
}
