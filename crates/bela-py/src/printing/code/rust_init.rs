//! The Rust code printer's Python side: its conditional
//! `known_functions` entries (`Pow`, `exp`), whose conditions are Rust
//! functions, its `indent_code`, `float_floor`/`float_ceiling`, and what
//! `rust_code` does before printing.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyType};
use bela_code_printing::code::rust;

/// The class attribute holding the class's own conditional entries, so
/// that the printer tells them from a user's.
const OWN: &str = "_rust_conditional";

/// `RustCodePrinter`'s class attributes: its own conditional entries,
/// `[(condition, method, style)]` lists.
pub(crate) fn set_class_attrs(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    let partial = py.import("functools")?.getattr("partial")?;
    let module = py.import("sympy_bela._sympy_bela")?;
    let cond = crate::native::function(module.as_any(), "_rust_condition")?;
    let own = PyDict::new(py);
    for name in rust::CONDITIONAL {
        let entries = PyList::empty(py);
        for (i, (method, style)) in rust::builtin_entries(name).iter().enumerate() {
            let c = partial.call1((&cond, *name, i))?;
            entries.append((c, *method, *style))?;
        }
        own.set_item(*name, entries)?;
    }
    cls.setattr(OWN, own)
}

/// The head of `float_floor` or `float_ceiling`.
#[pyfunction]
pub(crate) fn _rust_float_head(name: &str) -> PyResult<crate::PyHead> {
    let head = rust::prepare::float_head(name)
        .ok_or_else(|| pyo3::exceptions::PyValueError::new_err(format!("no function {name:?}")))?;
    Ok(crate::PyHead {
        inner: head.clone(),
    })
}

/// `printer._rewrite_known_functions(expr)`, and with `overrides` the
/// function overrides `rust_code` applies after it.
#[pyfunction]
#[pyo3(signature = (printer, expr, overrides=true))]
pub(crate) fn _rust_prepare<'py>(
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    overrides: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let receiver = crate::native::convert::retained_value(printer);
    let expression = crate::native::convert::retained_value(expr);
    let value = crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_expr::rust_prepare(c, &receiver, &expression, overrides)
    })?;
    crate::native::value_to_py(printer.py(), value, None)
}

/// `_print_SparseRepMatrix`: a sparse matrix is not printed as a dense
/// one (`doprint` would make it an immutable dense matrix), but refused
/// with `strict`, as `_print_not_supported` does.
pub(crate) fn refuse_sparse(printer: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<()> {
    let receiver = crate::native::convert::retained_value(printer);
    let expression = crate::native::convert::retained_value(expr);
    let message = crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_arguments::sparse_guard(c, &receiver, &expression)
    })?;
    if let Some(message) = message {
        return Err(super::not_implemented_error(printer.py(), message));
    }
    Ok(())
}
