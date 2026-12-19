//! Legacy engine consumers bridge dense fractions through their public class.
//! All construction, validation, cancellation and arithmetic are shared Ops.
use crate::polys::conv::{Py2, dom_to_py};
use pyo3::prelude::*;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::Dom;
type Obj<'py> = Bound<'py, PyAny>;

pub(crate) fn class(py: Python<'_>) -> PyResult<Obj<'_>> {
    py.import("sympy_bela.polys.polyclasses")?.getattr("DMF")
}

pub(crate) fn to_py<'py>(
    py: Python<'py>,
    num: Dmp,
    den: Dmp,
    lev: usize,
    dom: Dom,
) -> PyResult<Obj<'py>> {
    let _out = crate::polys::conv::with_out_dom(&dom);
    class(py)?.call1(((num.py(py)?, den.py(py)?), dom_to_py(py, &dom)?, lev))
}

pub(crate) fn parts(obj: &Obj<'_>) -> PyResult<Option<(Dmp, Dmp, usize, Dom)>> {
    let py = obj.py();
    if !obj.is_instance(&class(py)?)? {
        return Ok(None);
    }
    let host = crate::native::PyHost::new(py);
    let ctx = bela_native::Ctx::new(bela_core::Context::global(), &host);
    let raw = crate::native::convert::retained_value(obj);
    bela_native::ops::polys::dmf_object9::parts(&ctx, &raw)
        .map(Some)
        .map_err(|e| crate::native::error(py, e))
}
