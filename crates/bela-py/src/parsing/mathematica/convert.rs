//! Python callable/class views for shared full-form conversion policy.
use super::{Obj, fail, from_py, to_py};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule, PyTuple};
use bela_native::ops::{
    slim_vc1_mathematica_convert as kernel, slim_vc1_mathematica_tokens as tokens,
};
use bela_native::{Ctx, NativeError, Result, Value};
use bela_parsing::mathematica as mma;

struct Codec<'py> {
    py: Python<'py>,
    extension: std::cell::OnceCell<Py<PyModule>>,
}
impl<'py> Codec<'py> {
    fn new(py: Python<'py>) -> Self {
        Self {
            py,
            extension: std::cell::OnceCell::new(),
        }
    }
}
fn foreign(error: PyErr) -> NativeError {
    crate::foreign_errors::foreign(error).into()
}
impl tokens::TokenCodec for Codec<'_> {
    fn text(&self, c: &Ctx<'_>, value: &Value) -> Result<Option<String>> {
        tokens::TokenCodec::text(&super::TokenCodec(self.py), c, value)
    }
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
        tokens::TokenCodec::next(&super::TokenCodec(self.py), c, iterator)
    }
}
impl kernel::Codec for Codec<'_> {
    fn root(&self, _: &Ctx<'_>, name: &str) -> Result<Value> {
        let value = PyModule::import(self.py, "sympy_bela.sympy")
            .and_then(|module| module.getattr(name))
            .map_err(foreign)?;
        Ok(crate::native::convert::retained_value(&value))
    }
    fn begin_nodes(&self, _: &Ctx<'_>) -> Result<()> {
        let extension = PyModule::import(self.py, "sympy_bela._sympy_bela").map_err(foreign)?;
        let _ = self.extension.set(extension.unbind());
        Ok(())
    }
    fn helper(&self, _: &Ctx<'_>, name: &'static str) -> Result<Value> {
        let value = self
            .extension
            .get()
            .expect("node table initialized")
            .bind(self.py)
            .getattr(name)
            .map_err(foreign)?;
        Ok(crate::native::convert::retained_value(&value))
    }
    fn version(&self, _: &Ctx<'_>) -> Result<mma::IdentifierVersion> {
        super::identifier_version(self.py).map_err(foreign)
    }
}
fn view<'py>(py: Python<'py>, value: Value) -> PyResult<Obj<'py>> {
    crate::native::value_to_py(py, value, None)
}
fn apply<'py>(py: Python<'py>, name: &str, args: Vec<Value>) -> PyResult<Obj<'py>> {
    let value = crate::native::with_ctx(py, |c| kernel::helper(c, name, &args, &Codec::new(py)))?;
    view(py, value)
}
fn raw_args(args: &Bound<'_, PyTuple>) -> Vec<Value> {
    args.iter()
        .map(|value| crate::native::convert::retained_value(&value))
        .collect()
}
#[pyfunction]
fn _mma_fullform_to_list<'py>(py: Python<'py>, wmexpr: &str) -> PyResult<Obj<'py>> {
    to_py(py, &mma::fullform_to_list(wmexpr).map_err(fail)?)
}
#[pyfunction]
fn _mma_list_to_fullformsympy<'py>(pylist: &Obj<'py>) -> PyResult<Obj<'py>> {
    let py = pylist.py();
    let token = from_py(pylist)?;
    let value = crate::native::with_ctx(py, |c| {
        kernel::fullform_symbolic(c, &token, &Codec::new(py))
    })?;
    view(py, value)
}
#[pyfunction]
#[pyo3(signature = (*a))]
fn _mma_log<'py>(py: Python<'py>, a: &Bound<'py, PyTuple>) -> PyResult<Obj<'py>> {
    apply(py, "_mma_log", raw_args(a))
}
#[pyfunction]
fn _mma_log2<'py>(x: &Obj<'py>) -> PyResult<Obj<'py>> {
    apply(
        x.py(),
        "_mma_log2",
        vec![crate::native::convert::retained_value(x)],
    )
}
#[pyfunction]
fn _mma_log10<'py>(x: &Obj<'py>) -> PyResult<Obj<'py>> {
    apply(
        x.py(),
        "_mma_log10",
        vec![crate::native::convert::retained_value(x)],
    )
}
#[pyfunction]
#[pyo3(signature = (*a))]
fn _mma_arctan<'py>(py: Python<'py>, a: &Bound<'py, PyTuple>) -> PyResult<Obj<'py>> {
    apply(py, "_mma_arctan", raw_args(a))
}
#[pyfunction]
#[pyo3(signature = (*_a))]
fn _mma_null<'py>(py: Python<'py>, _a: &Bound<'py, PyTuple>) -> PyResult<Obj<'py>> {
    apply(py, "_mma_null", vec![])
}
#[pyfunction]
#[pyo3(signature = (*args))]
fn _mma_parse_function<'py>(py: Python<'py>, args: &Bound<'py, PyTuple>) -> PyResult<Obj<'py>> {
    apply(py, "_mma_parse_function", raw_args(args))
}
#[pyfunction]
fn _mma_node_conversions(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let value = crate::native::with_ctx(py, |c| kernel::node_conversions(c, &Codec::new(py)))?;
    view(py, value)?.cast_into().map_err(Into::into)
}
#[pyfunction]
fn _mma_fullformsympy_to_sympy<'py>(mform: &Obj<'py>) -> PyResult<Obj<'py>> {
    let py = mform.py();
    let value = crate::native::convert::retained_value(mform);
    let value = crate::native::with_ctx(py, |c| {
        kernel::fullform_to_sympy(c, &value, &Codec::new(py))
    })?;
    view(py, value)
}
#[pyfunction]
fn _mma_list_to_sympy<'py>(full: &Obj<'py>) -> PyResult<Obj<'py>> {
    let py = full.py();
    let token = from_py(full)?;
    let value = crate::native::with_ctx(py, |c| kernel::list_to_sympy(c, &token, &Codec::new(py)))?;
    view(py, value)
}
#[pyfunction]
fn _mma_parse<'py>(py: Python<'py>, s: &str) -> PyResult<Obj<'py>> {
    let full = mma::fullform_version(s, super::identifier_version(py)?).map_err(fail)?;
    let value = crate::native::with_ctx(py, |c| kernel::list_to_sympy(c, &full, &Codec::new(py)))?;
    view(py, value)
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_mma_fullform_to_list, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_list_to_fullformsympy, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_log, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_log2, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_log10, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_arctan, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_null, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_parse_function, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_node_conversions, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_fullformsympy_to_sympy, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_list_to_sympy, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_parse, m)?)?;
    Ok(())
}
