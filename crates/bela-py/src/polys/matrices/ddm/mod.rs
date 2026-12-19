//! The methods of the `DDM` shell (`sympy.polys.matrices.ddm.DDM`, a list of
//! row lists): structural ones on the Python objects, arithmetic through
//! the Rust values.

use pyo3::prelude::*;

use super::rep::{ddm_class, mat_dom};
use crate::polys::domains::ops;

type Obj<'py> = Bound<'py, PyAny>;
type R<'py> = PyResult<Bound<'py, PyAny>>;

mod arith;

pub(super) fn is_ddm(b: &Obj<'_>) -> PyResult<bool> {
    b.is_instance(ddm_class(b.py())?.as_any())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    arith::register(m)?;
    Ok(())
}
