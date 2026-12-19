//! Expression reconstruction, rewriting and host evaluation hooks.

use super::{PyHost, py_err};
use crate::native::convert::to_value;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use bela_core::{Context, Expr};
use bela_native::{Host, NativeError, Value};

pub(super) fn args_of(host: &PyHost<'_>, v: &Value) -> Result<Option<Vec<Value>>, NativeError> {
    let o = host.obj(v)?;
    let r = (|| -> PyResult<Vec<Value>> {
        let args = o.getattr(pyo3::intern!(host.py, "args"))?;
        args.try_iter()?.map(|a| to_value(&a?)).collect()
    })();
    r.map(Some).map_err(py_err)
}

pub(super) fn function_atoms(
    host: &PyHost<'_>,
    l: &Value,
) -> Result<Option<Vec<Value>>, NativeError> {
    let o = host.obj(l)?;
    let r = (|| -> PyResult<Vec<Value>> {
        let function = host.py.import("sympy_bela.core")?.getattr("Function")?;
        let atoms = o.call_method1(pyo3::intern!(host.py, "atoms"), (function,))?;
        atoms.try_iter()?.map(|a| to_value(&a?)).collect()
    })();
    r.map(Some).map_err(py_err)
}

pub(super) fn derivative_hook(
    host: &PyHost<'_>,
    expr: &Value,
    variables: &[Value],
) -> Result<Option<Value>, NativeError> {
    // These values already crossed the adapter. Forward them to the same
    // shared kernel, rather than exporting, rebinding and decoding them.
    let context = bela_native::Ctx::new(crate::ctx(), host);
    bela_native::ops::slim_te1_array_derivative::forward(&context, expr.clone(), variables)
}

pub(super) fn rewrite_name(host: &PyHost<'_>, rule: &Value) -> Result<String, NativeError> {
    match rule {
        Value::Str(s) => Ok(s.to_string()),
        v => {
            // `rule.__name__` (a class or function), else the name of
            // its type.
            let o = host.obj(v)?;
            match o.getattr(pyo3::intern!(host.py, "__name__")) {
                Ok(n) => n.str().and_then(|n| n.extract()).map_err(py_err),
                Err(e) if e.is_instance_of::<pyo3::exceptions::PyAttributeError>(host.py) => {
                    Ok(host.type_name(v))
                }
                Err(e) => Err(py_err(e)),
            }
        }
    }
}

pub(super) fn rewrite_method(
    host: &PyHost<'_>,
    node: &Value,
    method: &str,
    rule: &Value,
    args: &[Value],
    hints: &[(String, Value)],
) -> Result<Option<Value>, NativeError> {
    let py = host.py;
    let o = host.obj(node)?;
    let kw = PyDict::new(py);
    for (k, x) in hints {
        kw.set_item(k, host.obj(x)?).map_err(py_err)?;
    }
    let argv = args
        .iter()
        .map(|a| host.obj(a))
        .collect::<Result<Vec<_>, _>>()?;
    let rule = host.obj(rule)?;
    let r = (|| -> PyResult<Option<Bound<'_, PyAny>>> {
        match o.getattr(method) {
            Ok(m) if !m.is_none() => {
                return m.call(PyTuple::new(py, argv)?, Some(&kw)).map(Some);
            }
            Ok(_) => {}
            Err(e) if e.is_instance_of::<pyo3::exceptions::PyAttributeError>(py) => {}
            Err(e) => return Err(e),
        }
        // A class that overrides `Basic._eval_rewrite`.
        let name = pyo3::intern!(py, "_eval_rewrite");
        let own = o.get_type().getattr(name)?;
        if own.is(&crate::core::classes::basic(py)?.getattr(name)?) {
            return Ok(None);
        }
        let argv = PyTuple::new(py, argv)?;
        o.call_method(name, (rule, argv), Some(&kw)).map(Some)
    })();
    match r.map_err(py_err)? {
        Some(v) => Ok(Some(to_value(&v).map_err(py_err)?)),
        None => Ok(None),
    }
}

pub(super) fn rebuild(
    host: &PyHost<'_>,
    _ctx: &Context,
    node: &Value,
    args: Vec<Value>,
) -> Result<Value, NativeError> {
    let o = host.obj(node)?;
    let argv = args
        .iter()
        .map(|a| host.obj(a))
        .collect::<Result<Vec<_>, _>>()?;
    let r = PyTuple::new(host.py, argv)
        .and_then(|t| o.getattr(pyo3::intern!(host.py, "func"))?.call1(t))
        .map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn postprocess(host: &PyHost<'_>, v: Value) -> Result<Value, NativeError> {
    // No postprocessor registered (the usual case): no object made.
    if !crate::core::basic::postprocess_active(host.py) {
        return Ok(v);
    }
    let o = host.obj(&v)?;
    let r = crate::core::basic::postprocess(o).map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn subs_function(
    host: &PyHost<'_>,
    e: &Value,
    old: &Value,
    new: &Value,
) -> Result<Value, NativeError> {
    if let Some(value) = host.engine_function_substitution(e, old, new)? {
        return Ok(value);
    }
    let (e, old, new) = (host.obj(e)?, host.obj(old)?, host.obj(new)?);
    let r = crate::core::basic::subs::subs_function(&e, &old, &new).map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn evalf_hook(
    host: &PyHost<'_>,
    v: &Value,
    args: &[Value],
) -> Result<Option<Value>, NativeError> {
    let e = host.obj(v)?;
    let args = args
        .iter()
        .map(|a| host.obj(a))
        .collect::<Result<Vec<_>, _>>()?;
    match crate::core::expr::numeric::evalf_object(&e, &args).map_err(py_err)? {
        Some(r) => to_value(&r).map(Some).map_err(py_err),
        None => Ok(None),
    }
}

pub(super) fn units_simplify(host: &PyHost<'_>, e: &Expr) -> Result<Expr, NativeError> {
    let value = host.obj(&Value::Expr(e.clone()))?;
    let across = pyo3::types::PyBool::new(host.py, false)
        .to_owned()
        .into_any();
    crate::physics::_units_simplify(&value, &across, &host.py.None().into_bound(host.py))
        .and_then(|v| crate::require(&v))
        .map_err(py_err)
}

pub(super) fn simplify_hook(host: &PyHost<'_>, e: &Expr) -> Result<Option<Expr>, NativeError> {
    if !matches!(e.node(), bela_core::Node::Opaque(..)) {
        return Ok(None);
    }
    let input = host.obj(&Value::Expr(e.clone()))?;
    let defines =
        crate::core::basic::defines(input.get_type().as_any(), "_eval_simplify").map_err(py_err)?;
    if !defines {
        return Ok(None);
    }
    let r = host
        .py
        .import("sympy_bela._sympy_bela.simplify")
        .and_then(|m| m.getattr("simplify"))
        .and_then(|f| f.call1((input,)))
        .and_then(|v| crate::require(&v))
        .map_err(py_err)?;
    Ok(Some(r))
}
