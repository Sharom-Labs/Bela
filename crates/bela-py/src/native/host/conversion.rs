//! Python sympification, scalar conversion and truth testing.

use super::{PyHost, py_err};
use crate::native::convert::{foreign, to_value};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use bela_core::{Context, Error, Expr, Integer};
use bela_native::{NativeError, Value};

pub(super) fn sympify(host: &PyHost<'_>, ctx: &Context, v: &Value) -> Result<Value, NativeError> {
    match v {
        Value::Int(i) => Ok(Value::Expr(ctx.integer(i.clone()))),
        Value::Expr(_) => Ok(v.clone()),
        v => {
            let o = host.obj(v)?;
            let r = crate::core::sympify::sympify_value(&o).map_err(py_err)?;
            to_value(&r).map_err(py_err)
        }
    }
}

pub(super) fn sympify_text(host: &PyHost<'_>, v: &Value) -> Option<String> {
    let o = foreign(host.py, v)?;
    let s = o.cast_exact::<PyString>().ok()?;
    // A conversion registered for `str` comes before parsing.
    let str_type = host.py.get_type::<PyString>();
    let registered = |d: &Bound<'_, PyDict>| d.contains(&str_type).unwrap_or(true);
    if registered(crate::core::sympify::converter(host.py))
        || registered(crate::core::sympify::sympy_converter(host.py))
    {
        return None;
    }
    s.to_str().ok().map(str::to_owned)
}

pub(super) fn sympify_with(
    host: &PyHost<'_>,
    ctx: &Context,
    v: &Value,
    opts: &bela_native::SympifyOptions,
) -> Result<Value, NativeError> {
    // An exact `int` without a user conversion: `Integer(a)`.
    if let Value::Int(i) = v
        && crate::core::sympify::converter(host.py).is_empty()
    {
        return Ok(Value::Expr(ctx.integer(i.clone())));
    }
    let o = host.obj(v)?;
    let locals = match &opts.locals {
        Value::None => None,
        l => Some(host.obj(l)?),
    };
    let options = crate::core::sympify::Options {
        locals,
        convert_xor: opts.convert_xor,
        strict: opts.strict,
        rational: opts.rational,
        evaluate: opts.evaluate,
    };
    let r = crate::core::sympify::convert_with(&o, &options).map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn convert(host: &PyHost<'_>, ctx: &Context, v: &Value) -> Result<Expr, NativeError> {
    match v {
        Value::Expr(e) => Ok(e.clone()),
        Value::Int(i) => Ok(ctx.integer(i.clone())),
        v => crate::require(&host.obj(v)?).map_err(py_err),
    }
}

pub(super) fn truthy(host: &PyHost<'_>, v: &Value) -> Result<bool, NativeError> {
    match v {
        Value::None => Ok(false),
        Value::Bool(b) => Ok(*b),
        v => host.obj(v)?.is_truthy().map_err(py_err),
    }
}

pub(super) fn eq_bool(host: &PyHost<'_>, v: &Value, b: bool) -> Result<bool, NativeError> {
    match v {
        Value::Bool(x) => Ok(*x == b),
        Value::None => Ok(false),
        v => host.obj(v)?.eq(b).map_err(py_err),
    }
}

pub(super) fn eq_none(host: &PyHost<'_>, v: &Value) -> Result<bool, NativeError> {
    match v {
        Value::None => Ok(true),
        Value::Bool(_) => Ok(false),
        v => host.obj(v)?.eq(host.py.None()).map_err(py_err),
    }
}

pub(super) fn to_str(host: &PyHost<'_>, v: &Value) -> Result<String, NativeError> {
    // Bound<T>'s Display calls Python str() again. Decode the result instead:
    // one source string conversion must not invoke a returned str subclass.
    Ok(host
        .obj(v)?
        .str()
        .map_err(py_err)?
        .to_string_lossy()
        .into_owned())
}

pub(super) fn repr(host: &PyHost<'_>, v: &Value) -> Result<String, NativeError> {
    Ok(host
        .obj(v)?
        .repr()
        .map_err(py_err)?
        .to_string_lossy()
        .into_owned())
}

pub(super) fn str_arg(host: &PyHost<'_>, v: &Value) -> Option<String> {
    let o = foreign(host.py, v)?;
    let s = o.cast::<PyString>().ok()?;
    s.to_str().ok().map(str::to_owned)
}

pub(super) fn strict_bool(host: &PyHost<'_>, v: &Value, _name: &str) -> Result<bool, NativeError> {
    match v {
        Value::Bool(b) => Ok(*b),
        v => host.obj(v)?.extract::<bool>().map_err(py_err),
    }
}

pub(super) fn int(host: &PyHost<'_>, v: &Value) -> Result<Integer, NativeError> {
    match v {
        Value::Int(i) => Ok(i.clone()),
        v => {
            let o = host.obj(v)?;
            let i = host
                .py
                .get_type::<pyo3::types::PyInt>()
                .call1((o,))
                .map_err(py_err)?;
            crate::core::exact_integer(&i)
                .map_err(py_err)?
                .ok_or_else(|| NativeError::Core(Error::Type("int() result".into())))
        }
    }
}

pub(super) fn int_optional(host: &PyHost<'_>, v: &Value) -> Result<Option<Integer>, NativeError> {
    if let Value::Int(n) = v {
        return Ok(Some(n.clone()));
    }
    let object = host.obj(v)?;
    match host.py.get_type::<pyo3::types::PyInt>().call1((object,)) {
        Err(e) if e.is_instance_of::<pyo3::exceptions::PyTypeError>(host.py) => Ok(None),
        Err(e) => Err(py_err(e)),
        Ok(n) => crate::core::exact_integer(&n).map_err(py_err),
    }
}

pub(super) fn basic_expr(host: &PyHost<'_>, v: &Value) -> Result<Option<Expr>, NativeError> {
    let object = host.obj(v)?;
    let basic = host
        .py
        .import("sympy_bela.core.basic")
        .and_then(|m| m.getattr("Basic"))
        .map_err(py_err)?;
    if !object.is_instance(&basic).map_err(py_err)? {
        return Ok(None);
    }
    crate::require(&object).map(Some).map_err(py_err)
}

pub(super) fn index_integer(
    host: &PyHost<'_>,
    value: &Value,
) -> Result<bela_core::Integer, NativeError> {
    let o = host.obj(value)?;
    // SAFETY: a live Python object; PyNumber_Index implements the
    // runtime protocol, including custom __index__ and its errors.
    let n = unsafe { Bound::from_owned_ptr_or_err(host.py, pyo3::ffi::PyNumber_Index(o.as_ptr())) }
        .map_err(py_err)?;
    crate::core::bigint_from_py(&n)
        .map(bela_core::Integer::from)
        .map_err(py_err)
}

pub(super) fn float(host: &PyHost<'_>, v: &Value) -> Result<f64, NativeError> {
    match v {
        Value::Float(x) => Ok(*x),
        v => host
            .py
            .get_type::<pyo3::types::PyFloat>()
            .call1((host.obj(v)?,))
            .and_then(|f| f.extract::<f64>())
            .map_err(py_err),
    }
}

pub(super) fn try_sympify(
    host: &PyHost<'_>,
    _ctx: &Context,
    v: &Value,
    strict: bool,
) -> Result<Option<Value>, NativeError> {
    if let Value::Expr(_) = v {
        return Ok(Some(v.clone()));
    }
    let o = host.obj(v)?;
    let r = if strict {
        crate::core::basic::query::try_sympify(&o).map_err(py_err)?
    } else {
        match crate::core::sympify::sympify_value(&o) {
            Ok(r) => Some(r),
            Err(e) if crate::core::sympify::is_sympify_error(host.py, &e).map_err(py_err)? => None,
            Err(e) => return Err(py_err(e)),
        }
    };
    r.map(|r| to_value(&r).map_err(py_err)).transpose()
}

pub(super) fn basic(host: &PyHost<'_>, _ctx: &Context, v: &Value) -> Result<Expr, NativeError> {
    crate::matrices::require_sympified(&host.obj(v)?).map_err(py_err)
}
