//! The methods of the codegen classes: `Type.from_expr`, `cast_check`,
//! the float types' limits, `CodeBlock`'s, `Variable.deduced`,
//! `as_Declaration`, `Pointer.__getitem__`, ...
#[allow(unused_imports)]
use bela_codegen::prelude::*;

use pyo3::prelude::*;
use pyo3::types::PyFloat;
use bela_codegen::block;
use bela_codegen::types::Cast;
use bela_codegen::types::{self};
use bela_core::Expr;

use super::{PyEnv, done, to_arg};
use crate::{Out, ctx, require};

fn cast_out(py: Python<'_>, c: Cast) -> PyResult<Py<PyAny>> {
    Ok(match c {
        Cast::Expr(e) => Out(e).into_pyobject(py)?.unbind(),
        Cast::Float(f) => PyFloat::new(py, f).into_any().unbind(),
    })
}

/// `type.cast_check(value, rtol, atol)`.
#[pyfunction]
#[pyo3(signature = (t, value, rtol = None, atol = None))]
fn type_cast_check(
    py: Python<'_>,
    t: &Bound<'_, PyAny>,
    value: &Bound<'_, PyAny>,
    rtol: Option<&Bound<'_, PyAny>>,
    atol: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let t = require(t)?;
    let a = to_arg(value)?;
    let opt = |x: Option<&Bound<'_, PyAny>>| -> PyResult<Option<Expr>> {
        match x {
            Some(v) if !v.is_none() => Ok(Some(crate::core::sympify::sympify_expr(v)?)),
            _ => Ok(None),
        }
    };
    let (rtol, atol) = (opt(rtol)?, opt(atol)?);
    let env = PyEnv { py };
    let r = types::cast_check(ctx(), &t, &a, rtol, atol, &env);
    cast_out(py, done(py, r)?)
}

/// `type.cast_nocheck(value)`.
#[pyfunction]
fn type_cast_nocheck(
    py: Python<'_>,
    t: &Bound<'_, PyAny>,
    value: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let t = require(t)?;
    let a = to_arg(value)?;
    let env = PyEnv { py };
    let r = types::cast_nocheck(ctx(), &t, &a, &env);
    cast_out(py, done(py, r)?)
}

/// A property of a type: `max_exponent`, `min_exponent`, `max`, `tiny`,
/// `eps`, `dig`, `decimal_dig`, `min`.
#[pyfunction]
fn type_property(py: Python<'_>, t: &Bound<'_, PyAny>, name: &str) -> PyResult<Out> {
    let t = require(t)?;
    let r = bela_codegen::legacy::type_property(ctx(), &t, name);
    done(py, r).map(Out)
}

/// `CodeBlock.left_hand_sides` and `right_hand_sides`.
#[pyfunction]
fn block_sides(block: &Bound<'_, PyAny>) -> PyResult<(Out, Out)> {
    let b = require(block)?;
    Ok((
        Out(block::left_hand_sides(ctx(), &b)),
        Out(block::right_hand_sides(ctx(), &b)),
    ))
}

/// `CodeBlock.free_symbols`: the free symbols of the statements, less the
/// left-hand sides of the assignments.
#[pyfunction]
fn block_free_symbols<'py>(
    py: Python<'py>,
    block: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, pyo3::types::PySet>> {
    let b = require(block)?;
    pyo3::types::PySet::new(
        py,
        bela_codegen::legacy::block_free_symbols(ctx(), &b)
            .into_iter()
            .map(Out),
    )
}

/// `Pointer.__getitem__(key)`: `Element(self.symbol, key)`, a key that
/// isn't a sequence made one.
#[pyfunction]
fn pointer_getitem(py: Python<'_>, p: &Bound<'_, PyAny>, key: &Bound<'_, PyAny>) -> PyResult<Out> {
    let e = require(p)?;
    let symbol = bela_codegen::legacy::pointer_symbol(&e).map_err(crate::err)?;
    let env = PyEnv { py };
    let k = to_arg(key)?;
    done(
        py,
        bela_codegen::legacy::pointer_element(ctx(), symbol, k, &env),
    )
    .map(Out)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(type_cast_check, m)?)?;
    m.add_function(wrap_pyfunction!(type_cast_nocheck, m)?)?;
    m.add_function(wrap_pyfunction!(type_property, m)?)?;
    m.add_function(wrap_pyfunction!(block_sides, m)?)?;
    m.add_function(wrap_pyfunction!(block_free_symbols, m)?)?;
    m.add_function(wrap_pyfunction!(pointer_getitem, m)?)?;
    Ok(())
}
