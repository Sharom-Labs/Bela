//! `int_valued` and the borrowed Float/Rational comparison codec.

use pyo3::types::{PyFloat, PyInt};
use bela_native::ops::slim_co1_numbers as native;

use super::*;

// `int_valued(x)`: whether `x` (an int, float, Integer or Float) has an
// integer value.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__numbers__int_valued!()]
#[pyfunction]
pub(crate) fn int_valued(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    if x.is_instance_of::<PyInt>() || integer_value(x).is_some() {
        return Ok(true);
    }
    if x.is_exact_instance_of::<PyFloat>() {
        return Ok(native::float_int_valued(x.extract::<f64>()?));
    }
    Ok(float_mpf(x).is_some_and(|m| native::mpf_int_valued(&m)))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(int_valued, m)?)?;
    Ok(())
}
