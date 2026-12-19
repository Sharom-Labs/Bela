//! Python integer codecs for the shared core integer functions.
use super::classes;
use num_bigint::BigInt;
use num_traits::ToPrimitive as _;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyInt};
use bela_native::ops::slim_co1_intfunc as native;

use crate::require;

struct Int(BigInt);

impl<'py> IntoPyObject<'py> for Int {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self.0.to_i64() {
            Some(i) => Ok(i.into_pyobject(py)?.into_any()),
            None => Ok(self.0.into_pyobject(py)?.into_any()),
        }
    }
}

#[pyfunction]
pub(crate) fn _as_int<'py>(n: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if n.is_exact_instance_of::<PyInt>() {
        return Ok(n.clone());
    }
    let py = n.py();
    let integral = !n.is_instance_of::<PyBool>()
        && (n.is_instance_of::<PyInt>()
            || n.is_instance(&classes::integer(py)?)?
            || n.is_instance(&classes::numbers_integral(py)?)?);
    if !integral {
        return Err(crate::err(native::as_int_input(&n.repr()?.to_string())));
    }
    let value = match n.extract::<i64>() {
        Ok(i) => BigInt::from(i),
        Err(_) => n.extract()?,
    };
    Int(value).into_pyobject(py)
}

#[pyfunction]
fn _multiplicity(p: &Bound<'_, PyAny>, n: &Bound<'_, PyAny>) -> PyResult<i64> {
    let (pf, nf) = (
        require(p).ok().as_ref().and_then(native::fraction),
        require(n).ok().as_ref().and_then(native::fraction),
    );
    let (Some(pf), Some(nf)) = (pf, nf) else {
        return Err(crate::err(native::multiplicity_input(
            &p.str()?.to_string(),
            &n.str()?.to_string(),
        )));
    };
    native::multiplicity(&pf, &nf).map_err(crate::err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_as_int, m)?)?;
    m.add_function(wrap_pyfunction!(_multiplicity, m)?)?;
    Ok(())
}
