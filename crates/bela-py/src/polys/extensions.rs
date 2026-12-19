//! Binding projections for shared finite-extension operations.
use crate::polys::polyoptions::{invoke, invoke_value};
use pyo3::prelude::*;
use std::sync::Arc;
use bela_native::ops::slim_po1::slim_po1_extensions as shared;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{domain::Dom, finext::FinExtDom};

pub(crate) fn finite_extension(m: &Bound<'_, PyAny>) -> PyResult<Dom> {
    let value = invoke_value(
        m.py(),
        &shared::FINITE_EXTENSION,
        vec![crate::native::convert::retained_value(m)],
        vec![],
    )?;
    let __n16_source_14 = value;
    let Some(domain) = bela_native_polys::models::transport::domain(&__n16_source_14) else {
        unreachable!("finite-extension result codec")
    };
    Ok(domain.clone())
}
pub(crate) fn attr<'py>(
    py: Python<'py>,
    e: &Arc<FinExtDom>,
    name: &str,
) -> PyResult<Bound<'py, PyAny>> {
    invoke(
        py,
        &shared::FIELD,
        vec![
            bela_native::Value::Domain(Dom::FinExt(e.clone())),
            bela_native::Value::str(name),
        ],
    )
}
/// `K.drop(*symbols)`.
#[pyfunction]
fn _drop<'py>(
    py: Python<'py>,
    k: &Bound<'py, PyAny>,
    symbols: Vec<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    invoke(
        py,
        &shared::DROP,
        vec![
            crate::native::convert::retained_value(k),
            bela_native::Value::List(
                symbols
                    .iter()
                    .map(crate::native::convert::retained_value)
                    .collect(),
            ),
        ],
    )
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<crate::polys::domains::elements::ExtElem>()?;
    m.add(
        "_set_domain",
        crate::native::function(m.as_any(), "_adapter.ar4._set_domain")?,
    )?;
    m.add_function(wrap_pyfunction!(_drop, m)?)?;
    Ok(())
}
