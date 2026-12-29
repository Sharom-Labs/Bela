//! Runtime type/field adaptation. Permutation kernels live in the table.
use bela_combinatorics::perm::cycle::Cycle;
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// Transport a dict's stored cycle entries (without dispatching overrides).
pub(crate) fn cycle_of(c: &Bound<'_, PyAny>) -> PyResult<Cycle> {
    let d = c.cast::<PyDict>()?;
    let mut out = Cycle::default();
    for (k, v) in d.iter() {
        out.entries.push((k.extract()?, v.extract()?));
    }
    Ok(out)
}
