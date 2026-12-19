//! `sympy.core.power`: the constructor and methods of `Pow`.
//!
//! Each function takes the class or the instance first, as the method it
//! implements; `python/sympy_bela/core/power.py` binds them to the class.

use crate::{Out, require};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use bela_core::{Expr, Node};

/// `Pow.__new__(cls, b, e, evaluate=None)`.
#[pyfunction]
#[pyo3(signature = (_cls, b, e, evaluate=None))]
fn pow_new<'py>(
    _cls: &Bound<'py, PyAny>,
    b: &Bound<'py, PyAny>,
    e: &Bound<'py, PyAny>,
    evaluate: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    // The shared kernel (also behind `sqrt` and `cbrt`).
    let py = b.py();
    let (b, e) = (crate::native::to_value(b)?, crate::native::to_value(e)?);
    let evaluate = match evaluate {
        Some(v) => crate::native::to_value(v)?,
        None => bela_native::Value::None,
    };
    let r = crate::native::with_ctx(py, |ctx| {
        bela_native::ops::elementary::pow_new(ctx, &b, &e, &evaluate)
    })?;
    match r {
        // SymPy's cached `Pow.__new__`.
        bela_native::Value::Expr(e) => crate::wrappers::constructed_held(py, e),
        r => crate::native::value_to_py(py, r, None),
    }
}

fn parts(e: &Bound<'_, PyAny>) -> PyResult<[Expr; 2]> {
    let x = require(e)?;
    if let Node::Pow(be) = x.node() {
        return Ok(be.clone());
    }
    match &bela_core::order::sympy_args(&x)[..] {
        [b, e, ..] => Ok([b.clone(), e.clone()]),
        _ => Err(PyTypeError::new_err("not a power")),
    }
}

/// `Pow.base`.
#[pyfunction]
fn base(e: &Bound<'_, PyAny>) -> PyResult<Out> {
    let [b, _] = parts(e)?;
    Ok(Out(b))
}

/// `Pow.exp`.
#[pyfunction]
fn exp(e: &Bound<'_, PyAny>) -> PyResult<Out> {
    let [_, x] = parts(e)?;
    Ok(Out(x))
}

/// `Pow.kind`: the base's kind for a number exponent, else
/// `UndefinedKind`.
#[pyfunction]
fn pow_kind<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let [b, x] = parts(e)?;
    let kind = py.import("sympy_bela.kind")?;
    let xk = Out(x)
        .into_pyobject(py)?
        .getattr(pyo3::intern!(py, "kind"))?;
    if xk.is(&kind.getattr("NumberKind")?) {
        return Out(b).into_pyobject(py)?.getattr(pyo3::intern!(py, "kind"));
    }
    kind.getattr("UndefinedKind")
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(pow_new, m)?)?;
    m.add_function(wrap_pyfunction!(base, m)?)?;
    m.add_function(wrap_pyfunction!(exp, m)?)?;
    m.add_function(wrap_pyfunction!(pow_kind, m)?)?;
    Ok(())
}
