//! Python domain objects (`ZZ`, `QQ`, `ZZ[x]`, `QQ(x,y)`, `EX`, a
//! `PolyRing` or `FracField`) as `bela-polys` domains, and back.

use pyo3::prelude::*;
use bela_polys::domain::Dom;

/// Decode a retained domain through the shared native kernel.
pub fn dom_of(obj: &Bound<'_, PyAny>) -> PyResult<Dom> {
    let host = crate::native::PyHost::new(obj.py());
    let c = bela_native::Ctx::new(crate::ctx(), &host);
    bela_native::ops::slim_po1::slim_po1_conversion::domain(
        &c,
        &crate::native::convert::retained_value(obj),
    )
    .map_err(|e| crate::native::error(obj.py(), e))
}
pub fn dom_to_py<'py>(py: Python<'py>, k: &Dom) -> PyResult<Bound<'py, PyAny>> {
    crate::polys::domains::wrap_dom(py, k.clone())
}
