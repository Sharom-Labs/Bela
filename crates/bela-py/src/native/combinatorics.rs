//! Mechanical snapshots/allocation for native small combinatorics values.
//! Mathematics and snapshot validation belong to bela-native.

use bela_native::Value;
use bela_native::ops::combinatorics::objects::{self, Object};
use pyo3::prelude::*;
use pyo3::types::{PyTuple, PyType};

pub(super) fn snapshot(
    obj: &Bound<'_, PyAny>,
    mut field: impl FnMut(&Bound<'_, PyAny>) -> PyResult<Value>,
) -> PyResult<Option<Value>> {
    let name = obj.get_type().name()?.to_string();
    if !objects::supported(&name) {
        return Ok(None);
    }
    let py = obj.py();
    let cls = py
        .import("sympy_bela.combinatorics")?
        .getattr(name.as_str())?;
    if !obj.get_type().is(&cls) {
        return Ok(None);
    }
    let (kind, fields) = match name.as_str() {
        "Subset" => (
            60,
            vec![
                field(&obj.getattr("subset")?)?,
                field(&obj.getattr("superset")?)?,
            ],
        ),
        "IntegerPartition" => (
            61,
            vec![
                field(&obj.getattr("integer")?)?,
                field(&obj.getattr("partition")?)?,
            ],
        ),
        "Partition" => (
            62,
            obj.getattr("partition")?
                .try_iter()?
                .map(|v| field(&v?))
                .collect::<PyResult<_>>()?,
        ),
        "GrayCode" => (
            63,
            vec![field(&obj.getattr("n")?)?, field(&obj.getattr("rank")?)?],
        ),
        "Prufer" => (64, vec![field(&obj.getattr("prufer_repr")?)?]),
        "SymmetricPermutationGroup" => (110, vec![field(&obj.getattr("degree")?)?]),
        _ => unreachable!(),
    };
    objects::from_fields(crate::ctx(), kind, &Value::Tuple(fields))
        .map(Some)
        .map_err(|e| super::error(py, e))
}

pub(super) fn to_py<'py>(py: Python<'py>, object: &Object) -> PyResult<Bound<'py, PyAny>> {
    let cls = py
        .import("sympy_bela.combinatorics")?
        .getattr(object.class_name())?;
    let fields = super::convert::to_py(py, object.fields(), None)?;
    let args = fields.cast::<PyTuple>()?;
    match object {
        Object::GrayCode { .. } => cls.getattr("_at_rank")?.call(args, None),
        _ => cls.cast::<PyType>()?.call(args, None),
    }
}
