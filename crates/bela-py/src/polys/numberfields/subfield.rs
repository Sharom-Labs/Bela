//! Number-field adapter entry points over the shared operation table.
use crate::native::convert::{retained_value, to_py};
use pyo3::prelude::*;
use bela_native::ops::slim_po4_subfield;
use bela_polys::{anp::AlgDom, domain::Dom};

type Obj<'py> = Bound<'py, PyAny>;

pub(crate) fn algebraic_field(extensions: &[Obj<'_>], alias: Option<&Obj<'_>>) -> PyResult<Dom> {
    crate::host_attach(|py| {
        crate::native::with_ctx(py, |c| {
            let extensions = extensions.iter().map(retained_value).collect::<Vec<_>>();
            let alias = alias.map_or(bela_native::Value::None, retained_value);
            slim_po4_subfield::algebraic_field(c, &extensions, &alias)
        })
    })
}

pub(crate) fn field_ext<'py>(py: Python<'py>, field: &AlgDom) -> PyResult<Obj<'py>> {
    let value = crate::native::with_ctx(py, |c| slim_po4_subfield::field_ext(c, field))?;
    to_py(py, value, None)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "primitive_element",
            "to_number_field",
            "field_isomorphism",
            "is_isomorphism_possible",
            "field_isomorphism_pslq",
            "field_isomorphism_factor",
        ],
    )
}
