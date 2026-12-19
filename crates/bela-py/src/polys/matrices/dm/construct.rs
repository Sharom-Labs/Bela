//! Legacy DomainMatrix reduction; construction is shared.
use super::{Obj, R};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

#[pyfunction]
pub fn __reduce__<'py>(a: &Obj<'py>) -> R<'py> {
    let py = a.py();
    let rep = a.getattr("rep")?;
    let arg = if rep.is_instance_of::<PyList>() {
        rep.call_method0("to_list")?
    } else {
        py.get_type::<PyDict>().call1((&rep,))?
    };
    let cls = a.get_type();
    (cls, (arg, rep.getattr("shape")?, rep.getattr("domain")?))
        .into_pyobject(py)
        .map(|t| t.into_any())
}
