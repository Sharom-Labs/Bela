//! Python primitive/class views for the shared Token repr kernel.
use pyo3::prelude::*;
use pyo3::types::PyString;
use bela_native::ops::slim_vc1_codegen_printing as kernel;
use bela_native::{Ctx, NativeError, Result, Value};

pub(super) struct Codec<'py>(pub(super) Python<'py>);
fn foreign(error: PyErr) -> NativeError {
    crate::foreign_errors::foreign(error).into()
}
impl Codec<'_> {
    fn object(&self, value: &Value) -> PyResult<Bound<'_, PyAny>> {
        crate::native::value_to_py(self.0, value.clone(), None)
    }
}
impl kernel::Codec for Codec<'_> {
    fn string(&self, _: &Ctx<'_>, value: &Value) -> Result<String> {
        self.object(value)
            .map_err(foreign)?
            .extract()
            .map_err(foreign)
    }
    fn strings(&self, _: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
        self.object(value)
            .map_err(foreign)?
            .extract()
            .map_err(foreign)
    }
    fn integer(&self, _: &Ctx<'_>, value: &Value) -> Result<i64> {
        self.object(value)
            .map_err(foreign)?
            .extract()
            .map_err(foreign)
    }
    fn next(&self, _: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
        bela_native::ops::slim_vc1_geometry::ArgumentCodec::next(
            &crate::geometry::Codec(self.0),
            iterator,
        )
    }
    fn class(&self, _: &Ctx<'_>, value: &Value) -> Result<(Value, String)> {
        let class = self.object(value).map_err(foreign)?.get_type();
        let name = class.name().map_err(foreign)?.to_string();
        Ok((crate::native::convert::retained_value(class.as_any()), name))
    }
    fn is_tuple(&self, _: &Ctx<'_>, value: &Value) -> Result<bool> {
        self.object(value)
            .map_err(foreign)?
            .is_instance(&crate::core::classes::tuple(self.0).map_err(foreign)?)
            .map_err(foreign)
    }
    fn is_string(&self, _: &Ctx<'_>, value: &Value) -> Result<bool> {
        Ok(self
            .object(value)
            .map_err(foreign)?
            .is_instance_of::<PyString>())
    }
}
#[pyfunction]
pub(super) fn sympyrepr(
    obj: &Bound<'_, PyAny>,
    printer: &Bound<'_, PyAny>,
    joiner: &str,
) -> PyResult<String> {
    let py = obj.py();
    let raw = crate::native::convert::retained_value;
    crate::native::with_ctx(py, |c| {
        kernel::sympyrepr(c, &raw(obj), &raw(printer), joiner, &Codec(py))
    })
}
