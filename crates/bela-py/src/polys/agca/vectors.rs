//! Projection of a general source module element at an existing math boundary.
use pyo3::prelude::*;
use std::sync::Arc;

pub(crate) fn snapshot(
    object: &Bound<'_, PyAny>,
) -> PyResult<Option<Arc<bela_native::ModuleElementValue>>> {
    let host = crate::native::PyHost::new(object.py());
    let c = bela_native::Ctx::new(crate::ctx(), &host);
    let Some(handle) = crate::native::adopt_object(object)? else {
        return Ok(None);
    };
    let value = bela_native::Value::Shared(handle);
    bela_native::ops::polys::agca_elements::element_of(&c, &value)
        .map_err(|e| crate::native::error(object.py(), e))
}
