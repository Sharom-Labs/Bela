//! Extension submodules laid out like SymPy's packages
//! (`sympy_bela._sympy_bela.multipledispatch.dispatcher`, ...), so a glue module in
//! `python/sympy_bela` can take its whole surface with one import.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyModule};

/// Create `sympy_bela._sympy_bela.<path>` as a child of `parent`, fill it with
/// `fill` and register it in `sys.modules`. Its `__all__` lists every name
/// `fill` added, underscored ones included.
pub fn add<'py>(
    parent: &Bound<'py, PyModule>,
    path: &str,
    fill: impl FnOnce(&Bound<'py, PyModule>) -> PyResult<()>,
) -> PyResult<Bound<'py, PyModule>> {
    let py = parent.py();
    let leaf = path.rsplit('.').next().unwrap_or(path);
    let full = format!("sympy_bela._sympy_bela.{path}");
    let m = PyModule::new(py, leaf)?;
    m.setattr("__name__", &full)?;
    fill(&m)?;
    let names = PyList::empty(py);
    for key in m.dict().keys() {
        let name: String = key.extract()?;
        if !name.starts_with("__") {
            names.append(name)?;
        }
    }
    m.setattr("__all__", names)?;
    parent.setattr(leaf, &m)?;
    py.import("sys")?.getattr("modules")?.set_item(full, &m)?;
    Ok(m)
}

/// Set `names` of `from` (a submodule of `pkg`) on `pkg` too, as its whole
/// `__all__`: a package re-exporting its submodules' main names.
pub fn reexport(pkg: &Bound<'_, PyModule>, from: &[(&str, &[&str])]) -> PyResult<()> {
    let names = PyList::empty(pkg.py());
    for (sub, items) in from {
        let sub = pkg.getattr(*sub)?;
        for name in *items {
            pkg.setattr(*name, sub.getattr(*name)?)?;
            names.append(*name)?;
        }
    }
    pkg.setattr("__all__", names)
}
