//! `uniquely_named_symbol`, `_symbol` and `disambiguate` of
//! `sympy.core.symbol` (`bela_core::symbol_names`), and the `Dummy`
//! counter.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use bela_core::{Expr, symbol_names};

use super::super::classes;
use super::super::core_attr;

fn symbol_class(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    core_attr(py, &CELL, "symbol", "Symbol")
}

/// SymPy's `is_sequence`: a tuple, list or `Tuple`.
fn is_sequence(v: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(v.is_instance_of::<PyTuple>()
        || v.is_instance_of::<PyList>()
        || v.is_instance(&classes::tuple(v.py())?)?)
}

/// `_symbol(s, matching_symbol=None, **assumptions)`: `s` if a Symbol;
/// for a name, `matching_symbol` if it has that name, else
/// `Symbol(s, **assumptions)`.
#[pyfunction]
#[pyo3(signature = (s, matching_symbol=None, **assumptions))]
pub(super) fn _symbol<'py>(
    s: &Bound<'py, PyAny>,
    matching_symbol: Option<&Bound<'py, PyAny>>,
    assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = s.py();
    let symbol = symbol_class(py)?;
    if let Ok(name) = s.cast::<PyString>() {
        if let Some(m) = matching_symbol.filter(|m| m.is_truthy().unwrap_or(false))
            && m.getattr("name")?.eq(name)?
        {
            return Ok(m.clone());
        }
        return symbol.call((name,), assumptions);
    }
    if s.is_instance(&symbol)? {
        return Ok(s.clone());
    }
    Err(PyValueError::new_err(
        "symbol must be string for symbol name or Symbol",
    ))
}

// `uniquely_named_symbol(xname, exprs=(), compare=str, modify=None,
// **assumptions)`: a symbol named `xname` (or `(xname, default symbol)`),
// its name modified (by default a trailing number incremented) until
// `compare` tells it apart from every symbol and undefined function
// name of `exprs`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__symbol__uniquely_named_symbol!()]
#[pyfunction]
#[pyo3(
    signature = (xname, exprs=None, compare=crate::core::Arg::Omitted, modify=None, **assumptions),
    text_signature = "(xname, exprs=(), compare=str, modify=None, **assumptions)"
)]
pub(super) fn uniquely_named_symbol<'py>(
    xname: &Bound<'py, PyAny>,
    exprs: Option<&Bound<'py, PyAny>>,
    compare: crate::core::Arg<'py>,
    modify: Option<&Bound<'py, PyAny>>,
    assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = xname.py();
    let cmp = |v: &Bound<'py, PyAny>| -> PyResult<Bound<'py, PyAny>> {
        match &compare {
            crate::core::Arg::Given(c) => c.call1((v,)),
            crate::core::Arg::Omitted => Ok(v.str()?.into_any()),
        }
    };
    let (xname, default) = if is_sequence(xname)? {
        let (a, b): (Bound<'py, PyAny>, Bound<'py, PyAny>) = xname.extract()?;
        (a, Some(b))
    } else {
        (xname.clone(), None)
    };
    let x = cmp(&xname)?;
    let exprs = match exprs {
        Some(e) if e.is_truthy()? => e.clone(),
        _ => return _symbol(&x, default.as_ref(), assumptions),
    };
    let exprs: Vec<Expr> = if is_sequence(&exprs)? {
        exprs
            .try_iter()?
            .map(|e| crate::core::sympify::sympify_expr(&e?))
            .collect::<PyResult<_>>()?
    } else {
        vec![crate::core::sympify::sympify_expr(&exprs)?]
    };
    let names = symbol_names::symbol_names(&exprs)
        .into_iter()
        .map(|n| cmp(PyString::new(py, &n).as_any()))
        .collect::<PyResult<Vec<_>>>()?;
    let x = bela_native::ops::slim_co2_symbol::unique_name(
        x,
        &names,
        |x, n| x.eq(n),
        |x| match modify {
            Some(m) => m.call1((&x,)),
            None => {
                Ok(PyString::new(py, &symbol_names::numbered_string_incr(x.extract()?)).into_any())
            }
        },
    )?;
    _symbol(&x, default.as_ref(), assumptions)
}

/// `Dummy._count`: how many Dummies were numbered automatically.
#[pyfunction]
pub(super) fn _dummy_count() -> u64 {
    bela_core::dummy_count()
}

/// `Dummy._count = n`: number the following Dummies from `n`.
#[pyfunction]
pub(super) fn _set_dummy_count(n: u64) {
    bela_core::set_dummy_count(n);
}
