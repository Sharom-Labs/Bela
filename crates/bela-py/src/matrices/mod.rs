//! Matrix view/dunder bindings and value codecs. Shared policies live in
//! native-matrices/slim_ma1; algorithms and state remain engine owned.
pub(crate) mod dense;
mod expressions;
mod index;
mod methods;
mod numpy_conv;
pub(crate) mod rep;

use crate::attr::AttrExt as _;
use pyo3::prelude::*;

/// Adapt the engine's routing status to Python's binary protocol.
pub(crate) fn binop<'py>(
    py: Python<'py>,
    lhs: &bela_core::Expr,
    rhs: &bela_core::Expr,
    reflected: bool,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    match bela_matrices::expressions::ops::matrix_binary(lhs, rhs, reflected, name)
        .map_err(crate::err)?
    {
        None => Ok(None),
        Some(None) => Ok(Some(py.NotImplemented().into_bound(py))),
        Some(Some(value)) => crate::Out(value).into_pyobject(py).map(Some),
    }
}

/// Existing Python value codec: mutable matrices export their immutable view.
/// This is also the PyHost `basic` service and is used by other adapter modules.
pub(crate) fn require_sympified(x: &Bound<'_, PyAny>) -> PyResult<bela_core::Expr> {
    match crate::convert(x)? {
        Some(e) => Ok(e),
        None if x.has_attr("as_immutable")? => crate::require(&x.call_method0("as_immutable")?),
        None => crate::require(x),
    }
}

pub(crate) fn assoc(
    args: &Bound<'_, pyo3::types::PyTuple>,
    evaluate: bool,
    mul: bool,
) -> PyResult<crate::Out> {
    let args_value = crate::native::convert::retained_value(args.as_any());
    crate::native::with_ctx(args.py(), |c| {
        bela_native::ops::slim_ma1::expressions::associative(c, &args_value, evaluate, mul)
    })
    .map(crate::Out)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<rep::DenseRep>()?;
    m.add_class::<rep::MatrixEntryIterator>()?;
    methods::register(m)?;
    index::register(m)?;
    numpy_conv::register(m)?;
    expressions::register(m)
}
