//! Geometry binding codecs. Traversal, dispatch, warnings and result/error
//! policy live in the shared native kernels; Python only projects values.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};
use bela_core::{Expr, matrix_data::Matrix};
use bela_geometry::GArg;
use bela_native::ops::slim_vc1_geometry as kernel;
use bela_native::{NativeError, Value};

pub(crate) struct Codec<'py>(pub(crate) Python<'py>);
impl Codec<'_> {
    fn object(&self, value: &Value) -> PyResult<Bound<'_, PyAny>> {
        crate::native::value_to_py(self.0, value.clone(), None)
    }
}
fn foreign(error: PyErr) -> NativeError {
    crate::foreign_errors::foreign(error).into()
}
impl kernel::ArgumentCodec for Codec<'_> {
    fn converted(&self, value: &Value) -> bela_native::Result<Option<Expr>> {
        crate::convert(&self.object(value).map_err(foreign)?).map_err(foreign)
    }
    fn text(&self, value: &Value) -> bela_native::Result<Option<String>> {
        Ok(self
            .object(value)
            .map_err(foreign)?
            .cast::<PyString>()
            .ok()
            .map(ToString::to_string))
    }
    fn strict_text(&self, value: &Value) -> bela_native::Result<Option<String>> {
        let object = self.object(value).map_err(foreign)?;
        object
            .cast::<PyString>()
            .ok()
            .map(|text| text.to_str().map(str::to_owned))
            .transpose()
            .map_err(foreign)
    }
    fn expression_object(&self, value: &Value) -> bool {
        self.object(value)
            .is_ok_and(|object| object.is_instance_of::<crate::PyExpr>())
    }
    fn iterator(&self, _c: &bela_native::Ctx<'_>, value: &Value) -> bela_native::Result<Value> {
        self.object(value)
            .and_then(|object| object.try_iter())
            .map(|iterator| crate::native::convert::retained_value(iterator.as_any()))
            .map_err(foreign)
    }
    fn next(&self, iterator: &Value) -> bela_native::Result<Option<Value>> {
        let mut iterator = self
            .object(iterator)
            .map_err(foreign)?
            .cast_into::<pyo3::types::PyIterator>()
            .map_err(|e| foreign(e.into()))?;
        iterator
            .next()
            .transpose()
            .map(|value| value.as_ref().map(crate::native::convert::retained_value))
            .map_err(foreign)
    }
    fn matrix(&self, value: &Value) -> bela_native::Result<Matrix> {
        let project = || -> PyResult<_> {
            let (rows, cols, flat): (usize, usize, Vec<Bound<'_, PyAny>>) =
                self.object(value)?.call_method0("_rs")?.extract()?;
            let data = flat
                .iter()
                .map(crate::require)
                .collect::<PyResult<Vec<_>>>()?;
            Ok(Matrix::new(rows, cols, data))
        };
        project().map_err(foreign)
    }
}

pub(crate) fn garg(object: &Bound<'_, PyAny>) -> PyResult<GArg> {
    let py = object.py();
    let value = crate::native::convert::retained_value(object);
    crate::native::with_ctx(py, |c| kernel::argument_with(c, &value, &Codec(py)))
}
fn gargs(args: &Bound<'_, PyTuple>) -> PyResult<Vec<GArg>> {
    args.iter().map(|value| garg(&value)).collect()
}
fn gkw(kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Vec<(String, GArg)>> {
    kwargs
        .map(|kwargs| {
            kwargs
                .iter()
                .map(|(key, value)| Ok((key.extract()?, garg(&value)?)))
                .collect()
        })
        .unwrap_or_else(|| Ok(vec![]))
}

#[pyfunction]
#[pyo3(signature = (cls, *args, **kwargs))]
fn _geom_new<'py>(
    py: Python<'py>,
    cls: &str,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let (args, kwargs) = (gargs(args)?, gkw(kwargs)?);
    let value = crate::native::with_ctx(py, |c| kernel::construct(c, cls, &args, &kwargs, 2))?;
    // This is wrapper identity adaptation: spin mutates a RegularPolygon view,
    // so construction must not reuse an existing wrapper for the same node.
    if let Value::Expr(expression) = &value
        && bela_geometry::class(expression) == Some(bela_geometry::GeomClass::RegularPolygon)
    {
        crate::wrappers::forget(expression);
    }
    crate::native::value_to_py(py, value, None)
}
#[pyfunction]
#[pyo3(signature = (name, obj, *args, **kwargs))]
fn _geom<'py>(
    py: Python<'py>,
    name: &str,
    obj: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let receiver = garg(obj)?;
    let (args, kwargs) = (gargs(args)?, gkw(kwargs)?);
    let value = crate::native::with_ctx(py, |c| {
        kernel::invoke(c, name, &receiver, &args, &kwargs, 2)
    })?;
    crate::native::value_to_py(py, value, None)
}
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_geom_new, m)?)?;
    m.add_function(wrap_pyfunction!(_geom, m)?)?;
    Ok(())
}
