//! `sympy.core.numbers`: the constructors and methods of `Number`,
//! `Rational`, `Integer` and `Float` that SymPy defines in Python.
//!
//! Each function takes the instance first, as the method it implements;
//! `python/sympy_bela/core/numbers.py` binds them to the classes.

use num_bigint::BigInt;
use num_traits::{One, Zero};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBytes, PyDict, PyTuple};
use bela_core::{Expr, Node, Number, Special};

use super::core_attr;
use super::sympify::{as_expr, sympify_strict};

mod float;
mod integer;
mod number;
mod rational;
mod valued;

use crate::{Out, ctx, err, integer_from_py};
pub(crate) use float::*;
pub(crate) use integer::*;
pub(crate) use number::*;
pub(crate) use rational::*;

pub(crate) fn obj(py: Python<'_>, e: Expr) -> PyResult<Bound<'_, PyAny>> {
    Out(e).into_pyobject(py)
}

/// Non-coercing word probe, with signed overflow reported without an error.
fn exact_integer_parts(v: &Bound<'_, PyAny>) -> Option<(i64, i32)> {
    if !v.is_exact_instance_of::<pyo3::types::PyInt>() {
        return None;
    }
    let mut overflow = 0;
    // SAFETY: v is an exact PyLong and the GIL is held. Size overflow is
    // reported without allocating an exception; it takes the BigInt fallback.
    let value = unsafe { pyo3::ffi::PyLong_AsLongLongAndOverflow(v.as_ptr(), &mut overflow) };
    Some((value, overflow))
}

/// The value of an exact Python `int` that fits an `i64`.
pub(crate) fn exact_word(v: &Bound<'_, PyAny>) -> Option<i64> {
    match exact_integer_parts(v) {
        Some((value, 0)) => Some(value),
        _ => None,
    }
}

/// Exact Python integers only: subclasses must keep their conversion hooks.
pub(crate) fn exact_integer(v: &Bound<'_, PyAny>) -> PyResult<Option<bela_core::Integer>> {
    let Some((value, overflow)) = exact_integer_parts(v) else {
        return Ok(None);
    };
    Ok(Some(if overflow == 0 {
        value.into()
    } else {
        integer_from_py(exact_large_integer(v, overflow < 0)?)
    }))
}

/// Polynomial coefficients need owned BigInts, not expression-store handles.
/// Reuse the fast exact-PyLong boundary without interning those coefficients
/// into the symbolic context. Subclasses retain PyO3's conversion protocol.
pub(crate) fn bigint_from_py(v: &Bound<'_, PyAny>) -> PyResult<BigInt> {
    match exact_integer_parts(v) {
        Some((value, 0)) => Ok(value.into()),
        Some((_, overflow)) => exact_large_integer(v, overflow < 0),
        None => v.extract(),
    }
}

/// Exact PyLong only: avoid rebuilding the keyword dictionary used by
/// generic BigInt extraction, and use unsigned bytes for positive values.
fn exact_large_integer(v: &Bound<'_, PyAny>, negative: bool) -> PyResult<BigInt> {
    let py = v.py();
    let bits: usize = v.call_method0(pyo3::intern!(py, "bit_length"))?.extract()?;
    static SIGNED: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    let kwargs = if negative {
        Some(
            SIGNED
                .get_or_try_init(py, || {
                    let dict = PyDict::new(py);
                    dict.set_item(pyo3::intern!(py, "signed"), true)?;
                    Ok::<_, PyErr>(dict.unbind())
                })?
                .bind(py),
        )
    } else {
        None
    };
    let size = if negative {
        bits / 8 + 1
    } else {
        bits.div_ceil(8)
    };
    let bytes = v.call_method(
        pyo3::intern!(py, "to_bytes"),
        (size, pyo3::intern!(py, "little")),
        kwargs,
    )?;
    let bytes = bytes.cast::<PyBytes>()?.as_bytes();
    Ok(if negative {
        BigInt::from_signed_bytes_le(bytes)
    } else {
        BigInt::from_bytes_le(num_bigint::Sign::Plus, bytes)
    })
}

pub(crate) fn int_obj(py: Python<'_>, v: BigInt) -> PyResult<Bound<'_, PyAny>> {
    obj(py, ctx().integer(integer_from_py(v)))
}

pub(crate) fn rational_obj(py: Python<'_>, p: BigInt, q: BigInt) -> PyResult<Bound<'_, PyAny>> {
    if q.is_zero() {
        return special(py, if p.is_zero() { "nan" } else { "zoo" });
    }
    obj(py, ctx().rational(p, q).map_err(err)?)
}

pub(crate) fn special<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    obj(
        py,
        ctx().special(Special::from_name(name).expect("a special value")),
    )
}

/// A class of `sympy_bela.core.<module>`, for `isinstance` checks.
macro_rules! class {
    ($fn:ident, $module:literal, $name:literal) => {
        fn $fn(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
            static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
            core_attr(py, &CELL, $module, $name)
        }
    };
}

class!(basic_cls, "basic", "Basic");

class!(expr_cls, "expr", "Expr");

class!(number_cls, "numbers", "Number");

class!(rational_cls, "numbers", "Rational");

class!(integer_cls, "numbers", "Integer");

class!(tuple_cls, "containers", "Tuple");

class!(mod_cls, "mod", "Mod");

/// The numerator and denominator of an Integer or Rational node.
pub(crate) fn ratio(a: &Bound<'_, PyAny>) -> Option<(BigInt, BigInt)> {
    match as_expr(a)?.as_number()? {
        Number::Integer(i) => Some((i.to_big(), BigInt::one())),
        Number::Rational(r) => Some((r.numer().to_big(), r.denom().to_big())),
        Number::Float(_) => None,
    }
}

/// The integer of an Integer node.
pub(crate) fn integer_value(a: &Bound<'_, PyAny>) -> Option<BigInt> {
    match as_expr(a)?.as_number()? {
        Number::Integer(i) => Some(i.to_big()),
        _ => None,
    }
}

/// The mpf of a Float node.
pub(crate) fn float_mpf(a: &Bound<'_, PyAny>) -> Option<(u8, BigInt, BigInt, i64)> {
    match as_expr(a)?.as_number()? {
        Number::Float(f) => {
            let m = f.mpf();
            Some((m.sign, m.man.clone(), m.exp.to_big(), m.bc))
        }
        _ => None,
    }
}

/// The node of an expression.
pub(crate) fn node(a: &Bound<'_, PyAny>) -> PyResult<Expr> {
    as_expr(a).ok_or_else(|| PyTypeError::new_err("expected an expression"))
}

pub(crate) fn is_special(a: &Bound<'_, PyAny>, s: Special) -> bool {
    as_expr(a).is_some_and(|e| matches!(e.node(), Node::Special(t) if *t == s))
}

/// `_sympify(other)`, or None if that fails with a SympifyError.
pub(crate) fn strict_or_none<'py>(
    other: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    match sympify_strict(other) {
        Ok(v) => Ok(Some(v)),
        Err(e) if is_sympify_error(other.py(), &e)? => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn is_sympify_error(py: Python<'_>, e: &PyErr) -> PyResult<bool> {
    static CLS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(e.is_instance(py, &core_attr(py, &CLS, "sympify", "SympifyError")?))
}

/// `Number(other)`, or None if that fails (with a TypeError, ValueError or
/// SympifyError).
pub(crate) fn number_or_none<'py>(
    other: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = other.py();
    let args = PyTuple::new(py, [other.clone()])?;
    match number_new(&number_cls(py)?, &args) {
        Ok(v) => Ok(Some(v)),
        Err(e)
            if e.is_instance_of::<PyTypeError>(py)
                || e.is_instance_of::<PyValueError>(py)
                || is_sympify_error(py, &e)? =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    number::register(m)?;
    rational::register(m)?;
    integer::register(m)?;
    float::register(m)?;
    valued::register(m)?;
    Ok(())
}
