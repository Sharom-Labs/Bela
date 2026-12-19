//! ordering adapter support.

use crate::*;

/// The expressions sorted by `default_sort_key`.
#[pyfunction]
pub(crate) fn sort_by_key(args: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let mut v = exprs(args)?;
    let mut keys = bela_core::order::SortKeys;
    let mut keyed: Vec<(bela_core::order::Key, Expr)> =
        v.drain(..).map(|e| (keys.key(&e), e)).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, e)| Out(e)).collect())
}

/// Compare `default_sort_key(a)` with `default_sort_key(b)`: -1, 0 or 1.
#[pyfunction]
pub(crate) fn sort_key_cmp(a: PyRef<'_, PyExpr>, b: PyRef<'_, PyExpr>) -> PyResult<i32> {
    let mut keys = bela_core::order::SortKeys;
    let ordering = keys.key(&a.inner).cmp(&keys.key(&b.inner));
    take_callback_error()?;
    Ok(match ordering {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })
}

/// `ordered(args)`: by `_nodes`, then `default_sort_key`.
#[pyfunction]
pub(crate) fn ordered(args: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let py = args.py();
    let result = crate::native::call(
        py,
        "ordered",
        &pyo3::types::PyTuple::new(py, [args.clone()])?,
        None,
    )?;
    result
        .bind(py)
        .try_iter()?
        .map(|value| Ok(Out(require(&value?)?)))
        .collect()
}
