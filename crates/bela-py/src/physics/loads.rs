//! Legacy warning-provider and argument transport, with no load mathematics.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

#[pyfunction]
fn _mech_moved<'py>(name: &str, args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
    let py = args.py();
    let target = if name == "gravity" {
        "sympy.physics.mechanics.loads"
    } else {
        "sympy.physics.mechanics"
    };
    let text = format!(
        "\n        The {name} function has been moved.\n        Import it from \"{target}\".\n        "
    );
    let kw = PyDict::new(py);
    kw.set_item("deprecated_since_version", "1.13")?;
    kw.set_item("active_deprecations_target", "moved-mechanics-functions")?;
    PyModule::import(py, "sympy_bela.utilities.exceptions")?
        .getattr("sympy_deprecation_warning")?
        .call((text,), Some(&kw))?;
    let module = if name == "gravity" {
        "sympy_bela.physics.mechanics.loads"
    } else {
        "sympy_bela.physics.mechanics.inertia"
    };
    PyModule::import(py, module)?.getattr(name)?.call1(args)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_mech_moved, m)?)?;
    Ok(())
}
