//! Markov index-property marshaling; public analysis methods use the table.
use super::done;
use crate::{Out, ctx, require};
use pyo3::prelude::*;
use pyo3::types::PyDict;
#[allow(unused_imports)]
use bela_stats::prelude::*;

#[pyfunction]
pub(super) fn markov_index_of<'py>(p: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let result = PyDict::new(p.py());
    for (state, index) in done(ctx().markov_index_of(&require(p)?))? {
        result.set_item(Out(state), index)?;
    }
    Ok(result)
}
