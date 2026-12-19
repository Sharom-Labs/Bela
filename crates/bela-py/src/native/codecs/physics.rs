//! Original physics field transport, selected by its owner schema key.
use super::RecordCodec;
use pyo3::prelude::*;
use bela_native::record::{self, State};
pub(super) static UNITS: RecordCodec = RecordCodec {
    key: "physics.units",
    store: store_units,
    retains_origin: |name| name != "_node",
};
pub(super) static CONTROL: RecordCodec = RecordCodec {
    key: "physics.control",
    store: store_control,
    retains_origin: |name| name != "_node",
};

pub(super) fn store_units(
    py: Python<'_>,
    state: &State,
    name: String,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let native = if name == "_node" {
        bela_native::Value::Expr(crate::require(value)?)
    } else if value.is_none()
        || value.is_exact_instance_of::<pyo3::types::PyBool>()
        || value.is_exact_instance_of::<pyo3::types::PyInt>()
        || value.is_exact_instance_of::<pyo3::types::PyFloat>()
        || value.is_exact_instance_of::<pyo3::types::PyString>()
        || value.is_exact_instance_of::<pyo3::types::PyTuple>()
        || value.is_exact_instance_of::<pyo3::types::PyList>()
        || value.is_exact_instance_of::<pyo3::types::PyDict>()
    {
        // Builtin values cannot carry a custom shared-owner attribute. The
        // container encoder already reuses registered physics owners. Avoid
        // probing unrelated shared view protocols (and raising AttributeError
        // repeatedly) for every ordinary configuration assignment.
        super::super::physics_data::encode(value)?
    } else if let Some(object) = super::super::shared::extract(value)? {
        bela_native::Value::Shared(object)
    } else {
        super::super::physics_data::encode(value)?
    };
    let origin = (name != "_node").then(|| super::super::free_groups::raw(value.clone()));
    record::set_runtime(state, name, native, origin).map_err(|e| super::super::error(py, e))
}

pub(super) fn store_control(
    py: Python<'_>,
    state: &State,
    name: String,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let native = if let Ok(class) = value.cast::<pyo3::types::PyType>() {
        bela_native::Value::ClassIdentity(super::super::class_identity::capture(class.as_any())?)
    } else if name == "_node" {
        bela_native::Value::Expr(crate::require(value)?)
    } else if value.get_type().is_subclass(
        &py.import("sympy_bela.matrices.matrixbase")?
            .getattr("MatrixBase")?,
    )? {
        if let Ok(rep) = value.getattr("_storage")
            && let Ok(rep) = rep.cast::<crate::matrices::rep::DenseRep>()
        {
            bela_native::Value::Shared(rep.borrow().m.object())
        } else {
            super::super::to_value(value)?
        }
    } else {
        super::super::to_value(value)?
    };
    let origin = (name != "_node").then(|| super::super::free_groups::raw(value.clone()));
    record::set_runtime(state, name, native, origin).map_err(|e| super::super::error(py, e))
}
