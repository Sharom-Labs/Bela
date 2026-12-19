//! Strings, parsed by `sympy_bela.parsing.sympy_parser`.

use pyo3::exceptions::PySyntaxError;
use pyo3::types::{PyDict, PyString, PyTuple};

use crate::evaluating;

use super::*;

/// `s` parsed by `parse_expr`, with SymPy's transformations.
pub(crate) fn parse<'py>(
    s: &Bound<'py, PyString>,
    opts: &Options<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = s.py();
    if let Some(e) = native(s, opts)? {
        return Ok(e);
    }
    let parser = py.import("sympy_bela.parsing.sympy_parser")?;
    let mut transformations: Vec<Bound<'py, PyAny>> = parser
        .getattr("standard_transformations")?
        .try_iter()?
        .collect::<PyResult<_>>()?;
    if opts.rational {
        transformations.push(parser.getattr("rationalize")?);
    }
    if opts.convert_xor {
        transformations.push(parser.getattr("convert_xor")?);
    }
    let text = s.call_method1("replace", ("\n", ""))?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("local_dict", &opts.locals)?;
    kwargs.set_item("transformations", PyTuple::new(py, transformations)?)?;
    kwargs.set_item("evaluate", opts.evaluate.unwrap_or_else(evaluating))?;
    match parser.getattr("parse_expr")?.call((&text,), Some(&kwargs)) {
        Ok(v) => Ok(v),
        Err(e) => {
            let token = parser.getattr("TokenError")?;
            if !e.is_instance(py, &token) && !e.is_instance_of::<PySyntaxError>(py) {
                return Err(e);
            }
            let msg = format!("could not parse {}", text.repr()?);
            Err(suppress_context(
                py,
                sympify_error(py, msg, Some(e.into_value(py).into_bound(py).into_any())),
            ))
        }
    }
}

/// `parse_expr` of the standard case (no local names, `convert_xor`, not
/// `rational`, evaluating) by the native parser of `bela_parsing`, which
/// builds the same expression without Python's tokenizer and `eval`.
/// None when the input needs Python (or fails: Python then raises its own
/// error) or the result is a tuple (a Python `tuple` in SymPy).
fn native<'py>(
    s: &Bound<'py, PyString>,
    opts: &Options<'py>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let no_locals = match &opts.locals {
        None => true,
        Some(l) => l.is_none() || l.cast::<PyDict>().is_ok_and(|d| d.is_empty()),
    };
    if !no_locals || opts.rational || !opts.convert_xor || !opts.evaluate.unwrap_or_else(evaluating)
    {
        return Ok(None);
    }
    let text = s.to_str()?;
    let c = bela_core::Context::global();
    native_result(s.py(), bela_parsing::sympy::parse_expr(c, text))
}

/// A native parse's expression, or None for Python to parse instead: when
/// it failed or deferred an error (`Mod(x, 0)` is Python's to raise), or
/// its result is a Python `tuple` or bool in SymPy.
pub(crate) fn native_result(
    py: Python<'_>,
    r: Result<bela_core::Expr, bela_parsing::sympy::Fail>,
) -> PyResult<Option<Bound<'_, PyAny>>> {
    if bela_core::take_deferred_error().is_some() {
        return Ok(None);
    }
    use bela_core::{Compound, Node, Special};
    match r {
        // A tuple is a Python `tuple`, and `True`/`False` Python bools.
        Ok(e)
            if matches!(
                e.node(),
                Node::Compound(Compound::Tuple, _) | Node::Special(Special::True | Special::False)
            ) =>
        {
            Ok(None)
        }
        Ok(e) => Ok(Some(crate::Out(e).into_pyobject(py)?.into_any())),
        Err(_) => Ok(None),
    }
}

/// `raise err from None`.
pub(crate) fn suppress_context(py: Python<'_>, err: PyErr) -> PyErr {
    let value = err.value(py);
    let _ = value.setattr("__cause__", py.None());
    let _ = value.setattr("__suppress_context__", true);
    err
}
