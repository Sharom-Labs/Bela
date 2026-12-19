//! Primitive Python regex/type views for the shared deprecated translator.
use super::Obj;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_native::ops::slim_vc1_mathematica_translate as kernel;
use bela_native::{Ctx, NativeError, Result, Value};

struct Codec<'py>(Python<'py>);
impl Codec<'_> {
    fn object(&self, value: &Value) -> PyResult<Obj<'_>> {
        crate::native::value_to_py(self.0, value.clone(), None)
    }
}
fn foreign(error: PyErr) -> NativeError {
    crate::foreign_errors::foreign(error).into()
}
impl kernel::Codec for Codec<'_> {
    fn compile(&self, _: &Ctx<'_>, pattern: &str) -> Result<Value> {
        let re = PyModule::import(self.0, "re").map_err(foreign)?;
        let flags = re.getattr("VERBOSE").map_err(foreign)?;
        let pattern = re
            .call_method1("compile", (pattern, flags))
            .map_err(foreign)?;
        Ok(crate::native::convert::retained_value(&pattern))
    }
    fn string(&self, _: &Ctx<'_>, value: &Value) -> Result<String> {
        self.object(value)
            .map_err(foreign)?
            .extract()
            .map_err(foreign)
    }
    fn index(&self, _: &Ctx<'_>, value: &Value) -> Result<usize> {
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
    fn next(&self, _: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
        bela_native::ops::slim_vc1_geometry::ArgumentCodec::next(
            &crate::geometry::Codec(self.0),
            iterator,
        )
    }
    fn class_of(&self, _: &Ctx<'_>, value: &Value) -> Result<Value> {
        Ok(crate::native::convert::retained_value(
            self.object(value).map_err(foreign)?.get_type().as_any(),
        ))
    }
    fn is_dict(&self, _: &Ctx<'_>, value: &Value) -> Result<bool> {
        Ok(self
            .object(value)
            .map_err(foreign)?
            .is_instance_of::<PyDict>())
    }
    fn not_equal(&self, _: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool> {
        self.object(left)
            .map_err(foreign)?
            .ne(self.object(right).map_err(foreign)?)
            .map_err(foreign)
    }
}
#[pyfunction]
fn _mma_class_translations(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let value = crate::native::with_ctx(py, |c| kernel::class_translations(c, &Codec(py)))?;
    crate::native::value_to_py(py, value, None)?
        .cast_into()
        .map_err(Into::into)
}
#[pyfunction]
fn _mma_compile_dictionary<'py>(dic: &Obj<'py>) -> PyResult<Bound<'py, PyDict>> {
    let py = dic.py();
    let value = crate::native::convert::retained_value(dic);
    let value = crate::native::with_ctx(py, |c| kernel::compile_dictionary(c, &value, &Codec(py)))?;
    crate::native::value_to_py(py, value, None)?
        .cast_into()
        .map_err(Into::into)
}
#[pyfunction]
fn _mma_parse_old(translations: &Obj<'_>, s: &str) -> PyResult<String> {
    let py = translations.py();
    let value = crate::native::convert::retained_value(translations);
    crate::native::with_ctx(py, |c| kernel::parse_old(c, &value, s, &Codec(py)))
}
#[pyfunction]
#[pyo3(signature = (this, additional=None))]
fn _mma_init(this: &Obj<'_>, additional: Option<Bound<'_, PyAny>>) -> PyResult<()> {
    let py = this.py();
    let this = crate::native::convert::retained_value(this);
    let additional = additional
        .as_ref()
        .map(crate::native::convert::retained_value)
        .unwrap_or(Value::None);
    crate::native::with_ctx(py, |c| {
        kernel::initialize(c, &this, &additional, &Codec(py))
    })
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_mma_init, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_class_translations, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_compile_dictionary, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_parse_old, m)?)?;
    Ok(())
}
