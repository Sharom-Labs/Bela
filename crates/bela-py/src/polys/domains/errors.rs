//! SymPy's polynomial errors (`sympy.polys.polyerrors`) raised by the
//! domains.

use num_bigint::BigInt;
use num_traits::{Signed as _, Zero as _};
use pyo3::prelude::*;
use bela_polys::domain::PolyError;

/// An instance of the exception class `name` of `sympy_bela.polys.polyerrors`.
pub(crate) fn raise(name: &str, msg: String) -> PyErr {
    crate::host_attach(|py| {
        match py
            .import("sympy_bela.polys.polyerrors")
            .and_then(|m| m.getattr(name))
            .and_then(|c| c.call1((msg,)))
        {
            Ok(exc) => PyErr::from_value(exc),
            Err(e) => e,
        }
    })
}

pub(crate) fn coercion_failed(msg: String) -> PyErr {
    crate::CoercionFailed::new_err(msg)
}

pub(crate) fn domain_error(msg: String) -> PyErr {
    crate::DomainError::new_err(msg)
}

pub(crate) fn unification_failed(msg: String) -> PyErr {
    raise("UnificationFailed", msg)
}

/// The Python exception of a domain operation's error.
pub(crate) fn poly_error(e: PolyError) -> PyErr {
    use pyo3::exceptions::{PyTypeError, PyZeroDivisionError};
    match e {
        PolyError::ExactQuotientFailed => {
            crate::ExactQuotientFailed::new_err("exact quotient failed")
        }
        PolyError::NotInvertible => crate::NotInvertible::new_err("zero divisor"),
        PolyError::NotReversible => raise("NotReversible", "not reversible".into()),
        PolyError::Domain(m) => domain_error(m),
        PolyError::ZeroDivision => PyZeroDivisionError::new_err("division by zero"),
        PolyError::Memory => pyo3::exceptions::PyMemoryError::new_err(()),
        PolyError::ShiftOverflow => crate::cpython_messages::shift_overflow(),
        PolyError::Overflow(m) => pyo3::exceptions::PyOverflowError::new_err(m),
        PolyError::Value(m) => crate::cpython_messages::value_error(m),
        PolyError::Type(m) => PyTypeError::new_err(m),
        PolyError::Other(m) if m.starts_with("GeneratorsError: ") => {
            raise("GeneratorsError", m["GeneratorsError: ".len()..].into())
        }
        PolyError::Other(m) if m.starts_with("Cannot unify") => unification_failed(m),
        PolyError::Other(m) => coercion_failed(m),
        e => crate::PolynomialError::new_err(e.to_string()),
    }
}

/// Python's own error for the integer operation `a <op> 0` (`op` is `div`
/// for `divmod`, `rem` for `%`, otherwise `//`); its message depends on the
/// Python version.
pub(crate) fn int_zero_division(py: Python<'_>, a: &BigInt, op: &str) -> PyErr {
    let a = match a.into_pyobject(py) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let z = 0i64.into_pyobject(py).unwrap();
    let r = match op {
        "div" => a.divmod(&z),
        "rem" => a.rem(&z),
        _ => a.floor_div(&z),
    };
    match r {
        Err(e) => e,
        Ok(_) => pyo3::exceptions::PyZeroDivisionError::new_err("division by zero"),
    }
}

/// `PythonMPQ`'s error for `p / 0`: `__truediv__` first divides `p` and `0`
/// by `gcd(p, 0) = |p|`, so the message has the sign of `p`, and `0 / 0`
/// fails in that integer division.
pub(crate) fn mpq_zero_division(py: Python<'_>, p: &BigInt) -> PyErr {
    if p.is_zero() {
        return int_zero_division(py, p, "quo");
    }
    let s = if p.is_negative() { "-1" } else { "1" };
    pyo3::exceptions::PyZeroDivisionError::new_err(format!("Zero divisor {s}/0"))
}
