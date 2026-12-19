//! `sympy.core.mul`: the constructor and methods of `Mul`, and
//! `_keep_coeff`.
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/mul.py` binds them to the class.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use super::Truthy;
use super::add::assoc;
use crate::{Out, ctx, require};

/// SymPy's `_keep_coeff`: `coeff*factors` without distributing a numeric
/// coefficient over a sum unless `clear`; with `sign`, a coefficient of
/// -1 is distributed too.
#[pyfunction]
#[pyo3(name = "_keep_coeff", signature = (coeff, factors, clear=Truthy(true), sign=Truthy(false)))]
fn keep_coeff(
    coeff: &Bound<'_, PyAny>,
    factors: &Bound<'_, PyAny>,
    clear: Truthy,
    sign: Truthy,
) -> PyResult<Out> {
    let c = crate::core::sympify::sympify_expr(coeff)?;
    let f = crate::core::sympify::sympify_expr(factors)?;
    Ok(Out(ctx().keep_coeff_with(&c, &f, clear.0, sign.0)))
}

/// `Mul.__new__(cls, *args, evaluate=None)`.
#[pyfunction]
#[pyo3(signature = (_cls, *args, **kwargs), text_signature = "(cls, *args, evaluate=None, _sympify=True)")]
fn mul_new<'py>(
    _cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    assoc(_cls, args, kwargs, true)
}

/// `Mul._new_rawargs(self, *args)`.
#[pyfunction]
#[pyo3(signature = (e, *args, reeval=Truthy(true), **_kwargs))]
fn new_rawargs<'py>(
    e: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    reeval: Truthy,
    _kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    super::add::rawargs_for_instance(e, args, reeval.0)
}

/// `Mul._from_args(args, is_commutative=None)`.
#[pyfunction]
#[pyo3(signature = (_cls, args, is_commutative=None))]
fn from_args<'py>(
    _cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyAny>,
    is_commutative: Option<bool>,
) -> PyResult<Bound<'py, PyAny>> {
    super::add::raw_for_class(_cls, crate::exprs(args)?, true, is_commutative)
}

/// `Mul.kind`: the kinds of the factors combined by `Mul`'s kind
/// dispatcher.
#[pyfunction]
fn mul_kind<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let kinds = e
        .getattr(pyo3::intern!(py, "args"))?
        .try_iter()?
        .map(|a| a?.getattr(pyo3::intern!(py, "kind")))
        .collect::<PyResult<Vec<_>>>()?;
    e.getattr(pyo3::intern!(py, "_kind_dispatcher"))?
        .call1(PyTuple::new(py, kinds)?)
}

/// `self._eval_is_<fact>()`: the class's own handler of the fact.
#[pyfunction]
fn eval_fact(e: &Bound<'_, PyAny>, fact: &str) -> PyResult<Option<bool>> {
    let f = bela_core::assume::Fact::from_name(fact)
        .ok_or_else(|| pyo3::exceptions::PyValueError::new_err(fact.to_string()))?;
    Ok(bela_core::assume::eval_handler(&require(e)?, f).flatten())
}

/// `Mul._eval_is_commutative` and `Add._eval_is_commutative`:
/// `_fuzzy_group(a.is_commutative for a in self.args)`, None if any is
/// unknown, else whether all are True.
#[pyfunction]
fn args_commutative(e: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    let py = e.py();
    let values = e.getattr(pyo3::intern!(py, "args"))?.try_iter()?.map(|a| {
        let c = a?.getattr(pyo3::intern!(py, "is_commutative"))?;
        if c.is_none() {
            Ok(None)
        } else {
            Ok(Some(c.is_truthy()?))
        }
    });
    bela_native::ops::slim_co1_arithmetic::args_commutative(values)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(args_commutative, m)?)?;
    m.add_function(wrap_pyfunction!(eval_fact, m)?)?;
    m.add_function(wrap_pyfunction!(keep_coeff, m)?)?;
    m.add_function(wrap_pyfunction!(mul_new, m)?)?;
    m.add_function(wrap_pyfunction!(new_rawargs, m)?)?;
    m.add_function(wrap_pyfunction!(from_args, m)?)?;
    m.add_function(wrap_pyfunction!(mul_kind, m)?)?;
    Ok(())
}
