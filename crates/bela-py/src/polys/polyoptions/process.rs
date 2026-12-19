//! Internal callers use the shared option protocol kernel.
use pyo3::prelude::*;
pub fn is_domain(v: &Bound<'_, PyAny>) -> PyResult<bool> {
    let h = crate::native::PyHost::new(v.py());
    let c = bela_native::Ctx::new(crate::ctx(), &h);
    bela_native::ops::slim_po1::slim_po1_options::is_domain(
        &c,
        &crate::native::convert::retained_value(v),
    )
    .map_err(|e| crate::native::error(v.py(), e))
}
pub fn domain<'py>(v: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    super::invoke(
        v.py(),
        &bela_native::ops::slim_po1::slim_po1_options::OPTION_PREPROCESS,
        vec![
            bela_native::Value::str("domain"),
            crate::native::convert::retained_value(v),
        ],
    )
}
