//! `sympy.core.assumptions`'s helpers over the `is_<fact>` attributes:
//! `assumptions`, `common_assumptions`, `failing_assumptions` and
//! `check_assumptions`, and `_assume_defined`.

use crate::native::slim_co2::operation;
use pyo3::prelude::*;
use pyo3::types::PyFrozenSet;

/// `_assume_defined`: the names of the facts.
#[pyfunction]
fn _assume_defined(py: Python<'_>) -> PyResult<Bound<'_, PyFrozenSet>> {
    operation(py, "core._assume_defined", [], None)?
        .cast_into()
        .map_err(Into::into)
}

/// `ManagedProperties.__init__`'s deprecation warning.
#[pyfunction]
fn _managed_properties_deprecation(py: Python<'_>) -> PyResult<()> {
    let kw = pyo3::types::PyDict::new(py);
    kw.set_item("deprecated_since_version", "1.12")?;
    kw.set_item("active_deprecations_target", "managedproperties")?;
    super::classes::deprecation_warning(py)?.call(
        ("The ManagedProperties metaclass. Basic does not use metaclasses any more",),
        Some(&kw),
    )?;
    Ok(())
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_managed_properties_deprecation, m)?)?;
    m.add_function(wrap_pyfunction!(_assume_defined, m)?)?;
    for name in ["assumptions", "common_assumptions"] {
        m.add(
            name,
            crate::native::function(m.as_any(), &format!("_adapter.{name}"))?,
        )?;
    }
    Ok(())
}
