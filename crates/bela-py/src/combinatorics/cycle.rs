//! Runtime LaTeX printer adapters; Cycle operations live in the native table.
use super::perm::cycle_of;
use super::{cerr, is_perm, perm_array};
use pyo3::prelude::*;
use bela_combinatorics::perm::print;

pub(crate) fn array_form(e: &Bound<'_, PyAny>) -> PyResult<Vec<usize>> {
    if is_perm(e)? {
        return perm_array(e);
    }
    let c = cycle_of(e)?;
    if c.entries.is_empty() {
        return Ok(Vec::new());
    }
    c.list(None).map_err(cerr)
}
pub(crate) fn latex_cycle(_: &Bound<'_, PyAny>, e: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(print::latex(&array_form(e)?, true))
}
pub(crate) fn latex_permutation(p: &Bound<'_, PyAny>, e: &Bound<'_, PyAny>) -> PyResult<String> {
    let perms = p.py().import("sympy_bela.combinatorics.permutations")?;
    let cyclic = perms.getattr("_perm_cyclic")?.call1((p,))?.is_truthy()?;
    Ok(print::latex(&array_form(e)?, cyclic))
}
