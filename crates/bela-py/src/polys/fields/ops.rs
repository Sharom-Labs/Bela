//! Fraction binding transport; slot policy is shared with standalone C.
use super::element::PyFracElement;
use pyo3::prelude::*;
use bela_native::ops::slim_po3_fraction as kernel;

pub fn eq(py: Python<'_>, f: &PyFracElement, g: &Bound<'_, PyAny>) -> PyResult<bool> {
    let this = bela_native::Value::Shared(f.owner.object());
    let other = crate::native::convert::retained_value(g);
    crate::native::with_ctx(py, |c| kernel::equal(c, &this, &other))
}
pub fn binary(
    slf: &Bound<'_, PyFracElement>,
    other: &Bound<'_, PyAny>,
    op: char,
    reverse: bool,
) -> PyResult<Py<PyAny>> {
    let py = slf.py();
    let this = crate::native::convert::retained_value(slf.as_any());
    let other = crate::native::convert::retained_value(other);
    let value = crate::native::with_ctx(py, |c| {
        kernel::binary(c, &this, &other, kernel::Binary::from_char(op), reverse)
    })?;
    Ok(crate::native::convert::to_py(py, value, None)?.unbind())
}

/// The numerator and denominator after `evaluate` or `subs` (`method`)
/// with the generators given as fractions.
pub fn subst<'py>(
    py: Python<'py>,
    f: &PyFracElement,
    x: &Bound<'py, PyAny>,
    a: Option<&Bound<'py, PyAny>>,
    method: &str,
) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    use crate::native::convert::{retained_value, to_py};
    let n = retained_value(f.numer.bind(py));
    let d = retained_value(f.denom.bind(py));
    let x = retained_value(x);
    let a = a.map(retained_value);
    let (n, d) = crate::native::with_ctx(py, |c| {
        kernel::substitute(c, &n, &d, &x, a.as_ref(), method)
    })?;
    Ok((to_py(py, n, None)?, to_py(py, d, None)?))
}

pub fn frac_str(py: Python<'_>, f: &PyFracElement) -> PyResult<String> {
    let this = bela_native::Value::Shared(f.owner.object());
    crate::native::with_ctx(py, |c| kernel::format(c, &this))
}
