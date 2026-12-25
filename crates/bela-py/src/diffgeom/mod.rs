//! Bindings for `bela_diffgeom`, used by `python/sympy_bela/diffgeom`.
//!
//! The Python classes register themselves (`_dg_register`) when they are
//! defined; every method then calls one of these functions, which run the
//! core with the registered classes. Matrices cross back as lists of rows
//! and arrays as `(flat, shape)`, which the Python layer wraps.

use bela_native::ops::diffgeom21_model as model;
use pyo3::{
    sync::PyOnceLock,
    types::{PyDict, PyType},
};

use bela_core::Expr;
use bela_diffgeom::Role;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

mod fields;

fn published(py: Python<'_>) -> &Bound<'_, PyDict> {
    static TYPES: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    TYPES.get_or_init(py, || PyDict::new(py).unbind()).bind(py)
}

/// Bind runtime type metadata, without minting a second opaque identity.
pub(crate) fn canonical_class(
    cls: &Bound<'_, PyType>,
) -> PyResult<Option<bela_core::opaque::OpaqueClass>> {
    let module = crate::naming::module_of(cls)?;
    let label: String = cls.getattr("__name__")?.extract()?;
    let allowed = matches!(
        module.as_str(),
        "sympy_bela.diffgeom.manifold"
            | "sympy_bela.diffgeom.fields"
            | "sympy_bela.diffgeom.diffgeom"
    );
    if !allowed {
        return Ok(None);
    }
    let Some(role) = Role::from_name(&label) else {
        return Ok(None);
    };
    let class = model::canonical(role);
    published(cls.py()).set_item(class.id(), cls)?;
    if let Some(spec) = model::spec(role) {
        crate::native::classes::capture(cls, spec)?;
    }
    Ok(Some(class))
}

/// PRIVATE_FUNCTIONS: native canonical nodes have their published source class
/// even before a Python value has been materialized or cached for that node.
pub(crate) fn class_of<'py>(py: Python<'py>, e: &Expr) -> Option<Bound<'py, PyType>> {
    let class = match e.node() {
        bela_core::Node::Opaque(class, _) => class,
        bela_core::Node::Symbol(symbol) => symbol.subclass()?,
        _ => return None,
    };
    published(py)
        .get_item(class.id())
        .ok()
        .flatten()?
        .cast_into::<PyType>()
        .ok()
}

/// Allocation-only path used by Basic.__new__, including export candidates.
pub(crate) fn fresh_object<'py>(py: Python<'py>, e: &Expr) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(role) = model::role(e) else {
        return Ok(None);
    };
    let class = model::canonical(role);
    let actual = match e.node() {
        bela_core::Node::Opaque(class, _) => Some(class),
        bela_core::Node::Symbol(symbol) => symbol.subclass(),
        _ => None,
    };
    if actual != Some(&class) {
        return Ok(None);
    }
    let Some(cls) = published(py).get_item(class.id())? else {
        return Ok(None);
    };
    crate::wrappers::new_instance_raw(py, cls.cast::<PyType>()?, e.clone()).map(Some)
}

/// Materialize a calculated node using its live native owner, when it has one.
pub(crate) fn native_expression<'py>(
    py: Python<'py>,
    e: &Expr,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(role) = model::role(e) else {
        return Ok(None);
    };
    let class = model::canonical(role);
    let actual = match e.node() {
        bela_core::Node::Opaque(class, _) => Some(class),
        bela_core::Node::Symbol(symbol) => symbol.subclass(),
        _ => None,
    };
    if actual != Some(&class) {
        return Ok(None);
    }
    if !published(py).contains(class.id())? {
        let module = if role == Role::Dict {
            "sympy_bela.containers"
        } else {
            "sympy_bela.diffgeom.diffgeom"
        };
        py.import(module)?.getattr(model::name(role))?;
    }
    if let Some(value) = model::runtime_value(e).map_err(|error| crate::native::error(py, error))? {
        return crate::native::value_to_py(py, value, None).map(Some);
    }
    fresh_object(py, e)
}

/// `_dg_register(role, handle)`: register a class under the role named
/// after its SymPy base class.
#[pyfunction]
fn _dg_register(role: &str, handle: &super::opaque::PyOpaqueClass) -> PyResult<()> {
    let role = Role::from_name(role)
        .ok_or_else(|| PyValueError::new_err(format!("unknown diffgeom class {role:?}")))?;
    model::register(role, handle.class().clone());
    Ok(())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_dg_register, m)?)?;
    fields::register(m)?;
    Ok(())
}
