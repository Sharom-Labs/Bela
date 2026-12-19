//! `sympy.core.add`: the constructor and methods of `Add`.
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/add.py` binds them to the class.

mod signature;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};
use bela_core::Expr;

use super::Truthy;
use super::sympify::sympify_strict;
use crate::{Out, ctx, err, require};

/// The arguments of a constructor, sympified strictly.
pub(crate) fn strict_args(args: &Bound<'_, PyTuple>) -> PyResult<Vec<Expr>> {
    args.iter().map(|a| require(&sympify_strict(&a)?)).collect()
}

/// TypeError for a relational among the arguments of `cls` (`AssocOp.__new__`
/// and `Pow.__new__` disallow them).
pub(crate) fn no_relational(args: &[Expr], cls: &str) -> PyResult<()> {
    bela_native::ops::slim_co1_arithmetic::no_relational(args, cls).map_err(err)
}

/// SymPy's deprecation warning for each argument of `cls` (`Add`, `Mul`
/// or `Pow`) that isn't an `Expr` (`Basic()`, a `Poly`, a set).
pub(crate) fn warn_non_expr(py: Python<'_>, args: &[Expr], cls: &str) -> PyResult<()> {
    let expr = super::classes::expr(py)?;
    for a in args {
        if super::basic::node_isinstance(py, a, &expr)? {
            continue;
        }
        let name = super::basic::obj(py, a)?.get_type().name()?.repr()?;
        let message = bela_native::ops::slim_co1_arithmetic::non_expr_message(cls, &name);
        let kw = PyDict::new(py);
        kw.set_item("deprecated_since_version", "1.7")?;
        kw.set_item("active_deprecations_target", "non-expr-args-deprecated")?;
        kw.set_item("stacklevel", 4)?;
        super::classes::deprecation_warning(py)?.call((message,), Some(&kw))?;
    }
    Ok(())
}

/// `Add(*args, evaluate=None)` or `Mul(...)`, then the constructor
/// postprocessors.
pub(crate) fn assoc<'py>(
    cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
    mul: bool,
) -> PyResult<Bound<'py, PyAny>> {
    if let Some(kwargs) = kwargs {
        for (name, _) in kwargs.iter() {
            let name = name.extract::<String>()?;
            if name != "evaluate" && name != "_sympify" {
                return Err(pyo3::exceptions::PyTypeError::new_err(format!(
                    "AssocOp.__new__() got an unexpected keyword argument '{name}'"
                )));
            }
        }
    }
    let evaluate = kwargs
        .map(|kw| kw.get_item("evaluate"))
        .transpose()?
        .flatten();
    let signature = signature::signature(cls, args, kwargs, mul)?;
    let xs = strict_args(args)?;
    no_relational(&xs, if mul { "Mul" } else { "Add" })?;
    warn_non_expr(args.py(), &xs, if mul { "Mul" } else { "Add" })?;
    let evaluate = super::evaluate_arg(evaluate.as_ref())?;
    let standard = if mul {
        super::classes::mul(args.py())?
    } else {
        super::classes::add(args.py())?
    };
    if !cls.is(&standard) {
        let handle = super::basic::opaque_handle(cls.cast::<PyType>()?)?;
        let class = handle.cast::<crate::opaque::PyOpaqueClass>()?;
        let r = ctx().assoc_subclass_constructor(class.get().class(), xs, mul, evaluate);
        crate::take_callback_error()?;
        return Out(r.map_err(err)?).into_pyobject(args.py());
    }
    let r = ctx().assoc_constructor(xs, mul, evaluate, signature);
    crate::take_callback_error()?;
    super::basic::postprocess_deep(Out(r.map_err(err)?).into_pyobject(args.py())?.into_any())
}

/// `Add.__new__(cls, *args, evaluate=None, _sympify=True)`.
#[pyfunction]
#[pyo3(signature = (_cls, *args, **kwargs), text_signature = "(cls, *args, evaluate=None, _sympify=True)")]
fn add_new<'py>(
    _cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    assoc(_cls, args, kwargs, false)
}

/// Bind a raw native associative layout to its actual host constructor.
pub(crate) fn raw_for_class<'py>(
    cls: &Bound<'py, PyAny>,
    args: Vec<Expr>,
    mul: bool,
    commutative: Option<bool>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let standard = if mul {
        super::classes::mul(py)?
    } else {
        super::classes::add(py)?
    };
    let result = if cls.is(&standard) {
        ctx().assoc_from_args(None, args, mul, commutative)
    } else {
        let handle = super::basic::opaque_handle(cls.cast::<PyType>()?)?;
        let class = handle.cast::<crate::opaque::PyOpaqueClass>()?;
        ctx().assoc_from_args(Some(class.get().class()), args, mul, commutative)
    };
    crate::take_callback_error()?;
    Out(result.map_err(err)?).into_pyobject(py)
}

/// Invoke the actual receiver's `_from_args`, including user overrides.
pub(crate) fn rawargs_for_instance<'py>(
    e: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    reeval: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let current = e.getattr("is_commutative")?.extract::<Option<bool>>()?;
    let slot = bela_core::Context::rawargs_commutativity(current, reeval);
    e.call_method1("_from_args", (args, slot))
}

/// `Add._new_rawargs(self, *args)`.
#[pyfunction]
#[pyo3(signature = (e, *args, reeval=Truthy(true), **_kwargs))]
fn new_rawargs<'py>(
    e: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    reeval: Truthy,
    _kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    rawargs_for_instance(e, args, reeval.0)
}

/// `Add._from_args(args, is_commutative=None)`.
#[pyfunction]
#[pyo3(signature = (_cls, args, is_commutative=None))]
fn from_args<'py>(
    _cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyAny>,
    is_commutative: Option<bool>,
) -> PyResult<Bound<'py, PyAny>> {
    raw_for_class(_cls, crate::exprs(args)?, false, is_commutative)
}

/// `Add.kind`: the kind of the terms if they all have the same one, else
/// `UndefinedKind` (addition is a group operation).
#[pyfunction]
fn add_kind<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    bela_native::ops::slim_co1_kind::common_kind(
        || {
            Ok(e.getattr(pyo3::intern!(py, "args"))?
                .try_iter()?
                .map(|a| a?.getattr(pyo3::intern!(py, "kind"))))
        },
        |a, b| a.eq(b),
        |kind| match kind {
            Some(k) => Ok(k),
            None => py.import("sympy_bela.kind")?.getattr("UndefinedKind"),
        },
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(add_new, m)?)?;
    m.add_function(wrap_pyfunction!(new_rawargs, m)?)?;
    m.add_function(wrap_pyfunction!(from_args, m)?)?;
    m.add_function(wrap_pyfunction!(add_kind, m)?)?;
    Ok(())
}
