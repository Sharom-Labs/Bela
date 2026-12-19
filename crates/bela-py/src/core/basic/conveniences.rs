//! `Basic` methods SymPy builds from other operations: the deprecated
//! `expr_free_symbols`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet};

use crate::core::classes;

const EXPR_FREE_SYMBOLS: &str = "
        The expr_free_symbols property is deprecated. Use free_symbols to get
        the free symbols of an expression.
        ";

/// The `expr_free_symbols` of `e` into `out`: an atomic expression (or an
/// `Indexed`) is its own, the expression arguments of an expression give
/// theirs (a `Subs` without its variables), anything else has none.
fn collect<'py>(e: &Bound<'py, PyAny>, out: &Bound<'py, PySet>) -> PyResult<()> {
    let py = e.py();
    if !e.is_instance(&classes::expr(py)?)? {
        return Ok(());
    }
    let name = e.get_type().name()?;
    if e.is_instance(&classes::atomic_expr(py)?)? || name == "Indexed" {
        return out.add(e);
    }
    if e.is_instance(&classes::subs(py)?)? {
        let inner = PySet::empty(py)?;
        collect(&e.getattr("expr")?, &inner)?;
        for v in e.getattr("variables")?.try_iter()? {
            inner.discard(v?)?;
        }
        for v in inner.iter() {
            out.add(v)?;
        }
        return collect(&e.getattr("point")?, out);
    }
    for a in e.getattr(pyo3::intern!(py, "args"))?.try_iter()? {
        collect(&a?, out)?;
    }
    Ok(())
}

/// `e.expr_free_symbols` (deprecated in SymPy 1.9): the free symbols of
/// `e` that its expression nodes contain.
#[pyfunction]
fn expr_free_symbols<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PySet>> {
    let py = e.py();
    let kw = PyDict::new(py);
    kw.set_item("deprecated_since_version", "1.9")?;
    kw.set_item("active_deprecations_target", "deprecated-expr-free-symbols")?;
    // the caller of the property (whose getter calls this)
    kw.set_item("stacklevel", 3)?;
    classes::deprecation_warning(py)?.call((EXPR_FREE_SYMBOLS,), Some(&kw))?;
    let out = PySet::empty(py)?;
    collect(e, &out)?;
    Ok(out)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(expr_free_symbols, m)?)?;
    Ok(())
}
