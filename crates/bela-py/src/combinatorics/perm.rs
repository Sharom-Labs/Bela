//! Runtime type/field adaptation. Permutation kernels live in the table.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use bela_combinatorics::perm::cycle::Cycle;

/// SymPy's `is_sequence`: Python protocol/type metadata only.
pub(crate) fn is_sequence(x: &Bound<'_, PyAny>) -> bool {
    let py = x.py();
    let has = |name: &Bound<'_, PyString>| {
        crate::attr::hasattr(x.get_type().as_any(), name).unwrap_or(false)
            || (!x.is_instance_of::<crate::PyExpr>()
                && crate::attr::hasattr(x, name).unwrap_or(false))
    };
    !x.is_instance_of::<PyString>()
        && !x.is_instance_of::<PyDict>()
        && has(pyo3::intern!(py, "__getitem__"))
        && has(pyo3::intern!(py, "__iter__"))
}
/// Transport a dict's stored cycle entries (without dispatching overrides).
pub(crate) fn cycle_of(c: &Bound<'_, PyAny>) -> PyResult<Cycle> {
    let d = c.cast::<PyDict>()?;
    let mut out = Cycle::default();
    for (k, v) in d.iter() {
        out.entries.push((k.extract()?, v.extract()?));
    }
    Ok(out)
}
