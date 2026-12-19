//! The methods of the `SDM` shell (`sympy.polys.matrices.sdm.SDM`, a dict of
//! row dicts) and the module's functions (`sdm_irref`, ...).

use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_polys::matrices::sparse;

use super::rep::{dm_err, dod_dict, mat_dom, mat_shape, read_dod, read_sdm, sdm_class};
use crate::polys::domains::convert::to_py;
use crate::polys::domains::{dom_of, ops};

type Obj<'py> = Bound<'py, PyAny>;
type R<'py> = PyResult<Bound<'py, PyAny>>;

mod algos;
mod arith;

pub(super) fn ni<'py>(a: &Obj<'py>) -> R<'py> {
    Ok(a.py().NotImplemented().into_bound(a.py()))
}

#[doc = ""]

pub(super) fn is_sdm(b: &Obj<'_>) -> PyResult<bool> {
    b.is_instance(sdm_class(b.py())?.as_any())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    arith::register(m)?;
    algos::register(m)?;
    Ok(())
}
