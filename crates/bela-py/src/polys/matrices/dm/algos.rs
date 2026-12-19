//! Legacy `_solve` binding; numerical work belongs to the shared operation.
use super::super::rep::read_dm;
use super::Obj;
use super::access::out;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

/// `A._solve(b)`: a particular solution and the nullspace.
#[pyfunction]
pub fn _solve<'py>(a: &Obj<'py>, b: &Obj<'py>) -> PyResult<(Obj<'py>, Obj<'py>)> {
    let py = a.py();
    let result = crate::native::call(py, "DomainMatrix._solve", &PyTuple::new(py, [a, b])?, None)?;
    let result = result.bind(py).cast::<PyTuple>()?;
    // Preserve the original domain object and source publication contract.
    Ok((
        out(a, &read_dm(&result.get_item(0)?)?)?,
        out(a, &read_dm(&result.get_item(1)?)?)?,
    ))
}
