//! `doit`, `as_Basic`, and the renaming of bound symbols
//! (`canonical_variables`, `as_dummy`, `dummy_eq`). `Basic.replace` is the
//! shared native operation (`bela_native::ops::basic::REPLACE`).

use crate::attr::AttrExt as _;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet, PyTuple};

use crate::core::classes;

#[pyfunction]
#[pyo3(signature = (e, deep, hints))]
fn doit<'py>(
    e: &Bound<'py, PyAny>,
    deep: &Bound<'py, PyAny>,
    hints: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let hints = hints.copy()?;
    hints.set_item("deep", deep)?;
    let args = PyTuple::new(py, [e])?;
    crate::native::call(py, "Basic.doit", &args, Some(&hints)).map(|value| value.into_bound(py))
}

/// `e.canonical_variables`: the bound symbols mapped to the canonical
/// names `_0`, `_1`, ... (skipping names of free symbols).
#[pyfunction]
fn canonical_variables<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    let py = e.py();
    let reps = PyDict::new(py);
    if !e.has_attr(pyo3::intern!(py, "bound_symbols"))? {
        return Ok(reps);
    }
    let bound = e.getattr(pyo3::intern!(py, "bound_symbols"))?;
    let free = e.getattr(pyo3::intern!(py, "free_symbols"))?.call_method1(
        pyo3::intern!(py, "__sub__"),
        (PySet::new(
            py,
            bound.try_iter()?.collect::<PyResult<Vec<_>>>()?,
        )?,),
    )?;
    let names = PySet::empty(py)?;
    for s in free.try_iter()? {
        names.add(s?.getattr(pyo3::intern!(py, "name"))?)?;
    }
    let symbol = classes::symbol(py)?;
    let mut k = 0usize;
    for b in bound.try_iter()? {
        let b = b?;
        let mut d = symbol.call1((format!("_{k}"),))?;
        k += 1;
        if b.getattr(pyo3::intern!(py, "is_Symbol"))?.is_truthy()? {
            while names.contains(d.getattr(pyo3::intern!(py, "name"))?)? {
                d = symbol.call1((format!("_{k}"),))?;
                k += 1;
            }
        }
        reps.set_item(b, d)?;
    }
    Ok(reps)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(doit, m)?)?;
    m.add_function(wrap_pyfunction!(canonical_variables, m)?)?;
    Ok(())
}
