//! Order's public constructor codec; all argument policy is shared.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

/// `Order(expr, *args)`: `args` the variables (at 0), or `(variable,
/// point)` pairs.
#[pyfunction]
#[pyo3(signature = (_cls, expr, *args, **kwargs))]
fn order_new(
    py: Python<'_>,
    _cls: &Bound<'_, PyType>,
    expr: &Bound<'_, PyAny>,
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<PyAny>> {
    let args = PyTuple::new(
        py,
        [_cls.as_any().clone(), expr.clone()]
            .into_iter()
            .chain(args.iter())
            .collect::<Vec<_>>(),
    )?;
    crate::native::call(py, "order_new", &args, kwargs)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(order_new, m)?)?;
    crate::native::add_functions(m, &["order_in"])
}
