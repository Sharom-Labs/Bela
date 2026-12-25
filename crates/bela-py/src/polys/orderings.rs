//! Mathematical order enum codecs; source instances use the general object model.
use bela_polys::orderings::MonomialOrder;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

pub fn builtin(obj: &Bound<'_, PyAny>) -> PyResult<Option<MonomialOrder>> {
    let value = crate::native::to_value(obj)?;
    crate::native::with_ctx(obj.py(), |c| {
        bela_native::ops::polys::order_object15::canonical(c, &value)
    })
}

/// Render an immutable mathematical order as its source module singleton.
pub fn order_obj(py: Python<'_>, order: MonomialOrder) -> PyResult<Bound<'_, PyAny>> {
    py.import("sympy_bela.polys.orderings")?
        .getattr(order.name())
}

/// Mechanical forwarding for the legacy option-parser caller.
pub fn monomial_key<'py>(
    py: Python<'py>,
    order: Option<&Bound<'py, PyAny>>,
    gens: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let args = PyTuple::new(
        py,
        [
            order.cloned().unwrap_or_else(|| py.None().into_bound(py)),
            gens.cloned().unwrap_or_else(|| py.None().into_bound(py)),
        ],
    )?;
    crate::native::call(py, "monomial_key", &args, None).map(|value| value.into_bound(py))
}

pub fn order_of(obj: &Bound<'_, PyAny>) -> PyResult<MonomialOrder> {
    let order = monomial_key(obj.py(), Some(obj), None)?;
    builtin(&order)?.ok_or_else(|| {
        pyo3::exceptions::PyNotImplementedError::new_err(
            "only lex, grlex and grevlex rings are supported",
        )
    })
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(module, &["monomial_key", "build_product_order"])
}
