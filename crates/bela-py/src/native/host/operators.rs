//! Python arithmetic, equality and ordering protocols.

use super::{PyHost, py_err};
use crate::native as adapter;
use crate::native::convert::to_value;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_core::{Context, Expr};
use bela_native::{NativeError, Value};

pub(super) fn compare(
    host: &PyHost<'_>,
    op: &str,
    a: &Value,
    b: &Value,
) -> Result<bool, NativeError> {
    use pyo3::pyclass::CompareOp;
    let op = match op {
        "<" => CompareOp::Lt,
        "<=" => CompareOp::Le,
        ">" => CompareOp::Gt,
        _ => CompareOp::Ge,
    };
    let r = host
        .obj(a)?
        .rich_compare(host.obj(b)?, op)
        .map_err(py_err)?;
    r.is_truthy().map_err(py_err)
}

pub(super) fn lt(host: &PyHost<'_>, a: &Expr, b: &Expr) -> Result<bool, NativeError> {
    let a = host.obj(&Value::Expr(a.clone()))?;
    let b = host.obj(&Value::Expr(b.clone()))?;
    a.lt(b).map_err(py_err)
}

pub(super) fn binary_type_error(
    host: &PyHost<'_>,
    op: &str,
    a: &Value,
    b: &Value,
) -> Result<Option<String>, NativeError> {
    let (x, y) = (host.obj(a)?, host.obj(b)?);
    let r = match op {
        "*" => x.mul(&y).map(|_| ()),
        _ => x.gt(&y).map(|_| ()),
    };
    match r {
        Ok(()) => Ok(None),
        Err(e) if e.is_instance_of::<pyo3::exceptions::PyTypeError>(host.py) => {
            Ok(Some(e.value(host.py).str().map_err(py_err)?.to_string()))
        }
        Err(e) => Err(py_err(e)),
    }
}

pub(super) fn eq(host: &PyHost<'_>, a: &Value, b: &Value) -> Result<bool, NativeError> {
    host.obj(a)?.eq(host.obj(b)?).map_err(py_err)
}

pub(super) fn div(
    host: &PyHost<'_>,
    _ctx: &Context,
    a: &Value,
    b: &Value,
) -> Result<Value, NativeError> {
    let r = host.obj(a)?.div(host.obj(b)?).map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn mul(
    host: &PyHost<'_>,
    _ctx: &Context,
    a: &Value,
    b: &Value,
) -> Result<Value, NativeError> {
    let r = host.obj(a)?.mul(host.obj(b)?).map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn binary_operator(
    host: &PyHost<'_>,
    op: &str,
    a: &Value,
    b: &Value,
) -> Result<Option<Value>, NativeError> {
    let (a, b) = (host.obj(a)?, host.obj(b)?);
    let r = match op {
        "+" => a.add(b),
        "-" => a.sub(b),
        "*" => a.mul(b),
        "/" => a.div(b),
        "%" => a.rem(b),
        "**" => {
            // SAFETY: live operands and Python's None modulus; checked result
            // dispatches both numeric slots, including caller __rpow__ hooks.
            unsafe {
                Bound::from_owned_ptr_or_err(
                    host.py,
                    pyo3::ffi::PyNumber_Power(a.as_ptr(), b.as_ptr(), host.py.None().as_ptr()),
                )
            }
        }
        "&" => {
            // SAFETY: live operands; retain CPython's numeric slot and
            // reflected-slot dispatch, and propagate its original exception.
            unsafe {
                Bound::from_owned_ptr_or_err(
                    host.py,
                    pyo3::ffi::PyNumber_And(a.as_ptr(), b.as_ptr()),
                )
            }
        }
        "|" => {
            // SAFETY: both operands are live; the checked constructor preserves
            // CPython's reflected-slot dispatch and original exception.
            unsafe {
                Bound::from_owned_ptr_or_err(
                    host.py,
                    pyo3::ffi::PyNumber_Or(a.as_ptr(), b.as_ptr()),
                )
            }
        }
        "//" => {
            // SAFETY: live operands; CPython dispatches both numeric slots
            // and reports a NULL result through the checked constructor.
            unsafe {
                Bound::from_owned_ptr_or_err(
                    host.py,
                    pyo3::ffi::PyNumber_FloorDivide(a.as_ptr(), b.as_ptr()),
                )
            }
        }
        "<" => a.rich_compare(b, pyo3::basic::CompareOp::Lt),
        "<=" => a.rich_compare(b, pyo3::basic::CompareOp::Le),
        ">" => a.rich_compare(b, pyo3::basic::CompareOp::Gt),
        ">=" => a.rich_compare(b, pyo3::basic::CompareOp::Ge),
        _ => return Err(bela_core::Error::Unsupported(format!("runtime operator {op}")).into()),
    }
    .map_err(py_err)?;
    host.returned.borrow_mut().push(r.clone().unbind());
    to_value(&r).map(Some).map_err(py_err)
}

pub(super) fn rem(
    host: &PyHost<'_>,
    _ctx: &Context,
    a: &Value,
    b: &Value,
) -> Result<Value, NativeError> {
    let r = host.obj(a)?.rem(host.obj(b)?).map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn rem_verbatim(
    host: &PyHost<'_>,
    _ctx: &Context,
    a: &Value,
    b: &Value,
) -> Result<Value, NativeError> {
    host.obj(a)?
        .rem(host.obj(b)?)
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn add(
    host: &PyHost<'_>,
    _ctx: &Context,
    items: Vec<Value>,
) -> Result<Value, NativeError> {
    let items = items
        .iter()
        .map(|v| host.obj(v))
        .collect::<Result<Vec<_>, _>>()?;
    let r = crate::core::expr::add_of(host.py, items).map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn as_coeff_mul(
    host: &PyHost<'_>,
    _ctx: &Context,
    e: &Value,
    rational: bool,
) -> Result<(Value, Value), NativeError> {
    let kw = PyDict::new(host.py);
    kw.set_item("rational", rational).map_err(py_err)?;
    let (c, t): (Bound<'_, PyAny>, Bound<'_, PyAny>) = host
        .obj(e)?
        .call_method(pyo3::intern!(host.py, "as_coeff_Mul"), (), Some(&kw))
        .and_then(|r| r.extract())
        .map_err(py_err)?;
    Ok((to_value(&c).map_err(py_err)?, to_value(&t).map_err(py_err)?))
}
