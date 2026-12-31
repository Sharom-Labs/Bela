//! Materialize immutable Python tuples, not expression-backed key proxies.
use crate::{Out, PyExpr, ctx};
use bela_core::order::{Key, SortKeyCall, SortKeys};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyTuple};

pub(super) fn materialize<'py>(py: Python<'py>, key: &Key) -> PyResult<Bound<'py, PyAny>> {
    Ok(match key {
        Key::Int(n) => n.into_pyobject(py)?.into_any(),
        Key::Bool(b) => b.into_pyobject(py)?.to_owned().into_any(),
        Key::Float(f) => f.into_pyobject(py)?.into_any(),
        Key::Str(s) => s.as_ref().into_pyobject(py)?.into_any(),
        Key::Num(n) => Out(n.expr(ctx())).into_pyobject(py)?.into_any(),
        Key::DummyIndex(i) => match i.to_i64() {
            Some(i) => i.into_pyobject(py)?.into_any(),
            None => Out(ctx().number(bela_core::Number::Integer((**i).clone())))
                .into_pyobject(py)?
                .into_any(),
        },
        Key::Tuple(items) => PyTuple::new(
            py,
            items
                .iter()
                .map(|k| bela_core::recursion::with_stack(|| materialize(py, k)))
                .collect::<PyResult<Vec<_>>>()?,
        )?
        .into_any(),
    })
}

pub(super) fn expr_key<'py>(
    e: &Bound<'py, PyAny>,
    call: SortKeyCall,
) -> PyResult<Bound<'py, PyAny>> {
    let inner = e.cast::<PyExpr>()?.get().inner.clone();
    let key = SortKeys.key_with_call(&inner, call);
    crate::take_callback_error()?;
    if let Some(error) = bela_core::take_pending_error() {
        return Err(crate::err(error));
    }
    materialize(e.py(), &key)
}

#[pyfunction]
#[pyo3(signature = (item, *args, **kwargs))]
pub(super) fn _expr_sort_key<'py>(
    item: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let named = kwargs.map(|kw| kw.get_item("order")).transpose()?.flatten();
    if args.len() > 1 {
        return Err(PyTypeError::new_err(format!(
            "Basic.sort_key() takes from 1 to 2 positional arguments but {} were given",
            args.len() + 1
        )));
    }
    if let Some(kwargs) = kwargs {
        for (k, _) in kwargs.iter() {
            if k.extract::<String>()? != "order" {
                return Err(PyTypeError::new_err(format!(
                    "Basic.sort_key() got an unexpected keyword argument '{}'",
                    k.str()?
                )));
            }
        }
    }
    if !args.is_empty() && named.is_some() {
        return Err(PyTypeError::new_err(
            "Basic.sort_key() got multiple values for argument 'order'",
        ));
    }
    let (order, call) = if !args.is_empty() {
        (Some(args.get_item(0)?), SortKeyCall::Positional)
    } else if named.is_some() {
        (named, SortKeyCall::Keyword)
    } else {
        (None, SortKeyCall::Omitted)
    };
    if let Some(order) = order.as_ref().filter(|order| !order.is_none()) {
        return crate::native::slim_co2::operation(
            item.py(),
            "default_sort_key",
            [item.clone(), order.clone()],
            None,
        );
    }
    expr_key(item, call)
}
