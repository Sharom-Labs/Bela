//! The element operations of a domain (`K.add(a, b)`, `K.gcd(a, b)`, ...).

use pyo3::prelude::*;
use bela_polys::domain::{Coef, Dom};

use super::convert::{self, from_py};

/// An element of `d` from its Python object, converting a value of another
/// type as `K.convert` does.
pub(crate) fn elem(a: &Bound<'_, PyAny>, d: &Dom) -> PyResult<Coef> {
    if convert::of_type(a, d) {
        return from_py(a, d);
    }
    convert::convert(a, d)
}

/// `a in K`: whether `a` converts.
pub(crate) fn contains(d: &Dom, a: &Bound<'_, PyAny>) -> PyResult<bool> {
    if convert::not_a_coeff(a) {
        return Ok(false);
    }
    match convert::convert(a, d) {
        Ok(_) => Ok(true),
        Err(e) if e.is_instance_of::<crate::CoercionFailed>(a.py()) => Ok(false),
        Err(e) => {
            // SymPy's `__contains__` lets only `CoercionFailed` through as
            // `False`; other polynomial errors from conversions also mean
            // the value isn't an element.
            if e.is_instance_of::<crate::BasePolynomialError>(a.py()) {
                Ok(false)
            } else {
                Err(e)
            }
        }
    }
}
