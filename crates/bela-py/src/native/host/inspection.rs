//! Python type, identity, attribute and callable inspection.

use super::{PyHost, py_err};
use crate::native as adapter;
use crate::native::convert::foreign;
use pyo3::prelude::*;
use bela_core::{Context, Expr};
use bela_native::{Host, NativeError, Value};

pub(super) fn is_expression(host: &PyHost<'_>, value: &Value) -> Result<bool, NativeError> {
    host.obj(value)?
        .is_instance(&crate::core::classes::expr(host.py).map_err(py_err)?)
        .map_err(py_err)
}

pub(super) fn is_free_group_word(host: &PyHost<'_>, value: &Value) -> Result<bool, NativeError> {
    let module = adapter::free_groups::module(host.py).map_err(py_err)?;
    host.obj(value)?
        .is_instance(&module.getattr("FreeGroupElement").map_err(py_err)?)
        .map_err(py_err)
}

pub(super) fn is_sequence(host: &PyHost<'_>, value: &Value) -> Result<bool, NativeError> {
    host.py
        .import("sympy_bela.utilities.iterables")
        .and_then(|module| {
            module
                .getattr("is_sequence")?
                .call1((host.obj(value).map_err(|e| adapter::error(host.py, e))?,))?
                .is_truthy()
        })
        .map_err(py_err)
}

pub(super) fn hash_value(host: &PyHost<'_>, value: &Value) -> Result<i64, NativeError> {
    host.obj(value)?
        .hash()
        .map(|hash| hash as i64)
        .map_err(py_err)
}

pub(super) fn iterable(host: &PyHost<'_>, value: &Value) -> Result<bool, NativeError> {
    let object = host.obj(value)?;
    if object.hasattr("_iterable").map_err(py_err)? {
        return object
            .getattr("_iterable")
            .and_then(|flag| flag.is_truthy())
            .map_err(py_err);
    }
    match object.try_iter() {
        Ok(_) => {}
        Err(error) if error.is_instance_of::<pyo3::exceptions::PyTypeError>(host.py) => {
            return Ok(false);
        }
        Err(error) => return Err(py_err(error)),
    }
    if object.is_instance_of::<pyo3::types::PyString>()
        || object.is_instance_of::<pyo3::types::PyDict>()
    {
        return Ok(false);
    }
    let excluded = host
        .py
        .import("sympy_bela.utilities.iterables")
        .and_then(|m| m.getattr("NotIterable"))
        .map_err(py_err)?;
    Ok(!object.is_instance(&excluded).map_err(py_err)?)
}

pub(super) fn same_object(host: &PyHost<'_>, a: &Value, b: &Value) -> bool {
    // A language-builtin marker must not bless a Python callback merely
    // because somebody rebound its builtins-module entry to that callback.
    for (marker, other) in [(a, b), (b, a)] {
        if matches!(marker, Value::Builtin("isinstance")) {
            if let Some(object) = foreign(host.py, other) {
                if object.cast_exact::<pyo3::types::PyCFunction>().is_err()
                    || !object.getattr("__name__").is_ok_and(|name| {
                        name.extract::<&str>()
                            .is_ok_and(|name| name == "isinstance")
                    })
                {
                    return false;
                }
            }
        }
    }
    match (foreign(host.py, a), foreign(host.py, b)) {
        (Some(x), Some(y)) => x.is(&y),
        (Some(x), None) if matches!(b, Value::None) => x.is_none(),
        (None, Some(y)) if matches!(a, Value::None) => y.is_none(),
        (Some(x), None) if matches!(b, Value::NotImplemented) => x.is(host.py.NotImplemented()),
        (None, Some(y)) if matches!(a, Value::NotImplemented) => y.is(host.py.NotImplemented()),
        (Some(x), None)
            if matches!(
                b,
                Value::Bool(_) | Value::Class(_) | Value::Builtin("zoo" | "isinstance")
            ) =>
        {
            host.obj(b).is_ok_and(|class| x.is(&class))
        }
        (None, Some(y))
            if matches!(
                a,
                Value::Bool(_) | Value::Class(_) | Value::Builtin("zoo" | "isinstance")
            ) =>
        {
            host.obj(a).is_ok_and(|class| class.is(&y))
        }
        _ => bela_native::NativeHost.same_object(a, b),
    }
}

pub(super) fn builtin_function(host: &PyHost<'_>, v: &Value) -> Option<bela_core::Func> {
    let cls = foreign(host.py, v)?;
    crate::core::function::classes::core_class(cls.cast::<pyo3::types::PyType>().ok()?)
}

pub(super) fn type_name(host: &PyHost<'_>, v: &Value) -> String {
    match host.obj(v) {
        Ok(o) => o
            .get_type()
            .name()
            .map_or_else(|_| "?".into(), |n| n.to_string()),
        Err(_) => "?".into(),
    }
}

pub(super) fn func_name(host: &PyHost<'_>, v: &Value) -> String {
    // `getattr(getattr(x, 'func', x), '__name__', typ)`, after the
    // last dot.
    let py = host.py;
    let name = host.obj(v).ok().and_then(|o| {
        let f = o.getattr(pyo3::intern!(py, "func")).unwrap_or(o);
        let n = f.getattr(pyo3::intern!(py, "__name__")).ok()?;
        n.extract::<String>().ok()
    });
    let name = name.unwrap_or_else(|| host.type_name(v));
    match name.rsplit_once('.') {
        Some((_, last)) => last.to_string(),
        None => name,
    }
}

pub(super) fn type_repr(host: &PyHost<'_>, v: &Value) -> String {
    match host.obj(v) {
        Ok(o) => o
            .get_type()
            .repr()
            .map_or_else(|_| "?".into(), |r| r.to_string()),
        Err(_) => "?".into(),
    }
}

pub(super) fn is_explicit_matrix(host: &PyHost<'_>, v: &Value) -> bool {
    host.obj(v).is_ok_and(|o| {
        o.getattr(pyo3::intern!(host.py, "is_Matrix"))
            .is_ok_and(|m| m.is_truthy().unwrap_or(false))
    })
}

pub(super) fn is_callable(host: &PyHost<'_>, v: &Value) -> bool {
    host.obj(v).is_ok_and(|o| o.is_callable())
}

pub(super) fn is_function(host: &PyHost<'_>, f: &Value) -> bool {
    let Some(o) = foreign(host.py, f) else {
        return false;
    };
    host.py
        .import("types")
        .and_then(|t| t.getattr("FunctionType"))
        .and_then(|t| o.is_instance(&t))
        .unwrap_or(false)
}

pub(super) fn diff_wrt(host: &PyHost<'_>, _ctx: &Context, v: &Value) -> bool {
    host.flag(v, "_diff_wrt")
}

pub(super) fn is_array_object(host: &PyHost<'_>, v: &Value) -> bool {
    let Ok(o) = host.obj(v) else { return false };
    let py = host.py;
    [
        crate::core::classes::matrix_base(py),
        crate::core::classes::ndim_array(py),
        crate::core::classes::matrix_expr(py),
    ]
    .into_iter()
    .any(|c| c.is_ok_and(|c| o.is_instance(&c).unwrap_or(false)))
}

pub(super) fn is_builtin(host: &PyHost<'_>, v: &Value, name: &str) -> bool {
    match v {
        Value::Builtin(n) => *n == name,
        Value::Foreign(_) => match (
            foreign(host.py, v),
            adapter::convert::to_py(host.py, Value::Builtin(name_static(name)), None),
        ) {
            (Some(o), Ok(b)) => o.is(&b),
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn has_attr(host: &PyHost<'_>, v: &Value, name: &str) -> bool {
    host.obj(v)
        .is_ok_and(|o| o.getattr(name).is_ok_and(|m| !m.is_none()))
}

pub(super) fn flag(host: &PyHost<'_>, v: &Value, name: &str) -> bool {
    host.obj(v).is_ok_and(|o| {
        o.getattr(name)
            .is_ok_and(|m| m.is_truthy().unwrap_or(false))
    })
}

pub(super) fn defines(host: &PyHost<'_>, v: &Value, name: &str) -> bool {
    let Ok(o) = host.obj(v) else { return false };
    o.getattr(pyo3::intern!(host.py, "_kind"))
        .and_then(|k| k.eq("UserClass"))
        .unwrap_or(false)
        && crate::core::basic::defines(o.get_type().as_any(), name).unwrap_or(false)
}

pub(super) fn function_class(host: &PyHost<'_>, v: &Value) -> Option<String> {
    let o = foreign(host.py, v)?;
    let fc = host
        .py
        .import("sympy_bela.core.function")
        .and_then(|m| m.getattr("FunctionClass"))
        .ok()?;
    if !o.is_instance(&fc).ok()? {
        return None;
    }
    o.getattr("__name__").ok()?.extract::<String>().ok()
}

pub(super) fn is_type(host: &PyHost<'_>, v: &Value) -> bool {
    match v {
        Value::Class(_) => true,
        Value::Foreign(_) => foreign(host.py, v).is_some_and(|o| crate::core::basic::is_type(&o)),
        _ => false,
    }
}

pub(super) fn class_of(host: &PyHost<'_>, v: &Value) -> Result<Value, NativeError> {
    // Native containers already declare their concrete runtime type. Asking
    // for that type must not publish their (possibly opaque) child values.
    let t = match v {
        Value::Tuple(_) => host.py.get_type::<pyo3::types::PyTuple>().into_any(),
        Value::List(_) => host.py.get_type::<pyo3::types::PyList>().into_any(),
        Value::Dict(_) => host.py.get_type::<pyo3::types::PyDict>().into_any(),
        Value::Set(_) => host.py.get_type::<pyo3::types::PySet>().into_any(),
        Value::FrozenSet(_) => host.py.get_type::<pyo3::types::PyFrozenSet>().into_any(),
        _ => host.obj(v)?.get_type().into_any(),
    };
    Ok(Value::Foreign(std::sync::Arc::new(
        adapter::convert::PyObj(t.unbind()),
    )))
}

pub(super) fn instances(
    host: &PyHost<'_>,
    nodes: &[Expr],
    classes: &[Value],
) -> Result<Vec<bool>, NativeError> {
    let types = classes
        .iter()
        .map(|c| host.obj(c))
        .collect::<Result<Vec<_>, _>>()?;
    let test = crate::core::basic::query::TypeTest::new(types).map_err(py_err)?;
    nodes
        .iter()
        .map(|n| test.test(host.py, n).map_err(py_err))
        .collect()
}

/// The `'static` name of a native default the table declares.
fn name_static(name: &str) -> &'static str {
    match name {
        "_iszero" => "_iszero",
        "count_ops" => "count_ops",
        "fu_measure" => "fu_measure",
        "Reals" => "Reals",
        "_simplify" => "_simplify",
        "cancel" => "cancel",
        "Symbol" => "Symbol",
        "global_assumptions" => "global_assumptions",
        "Complexes" => "Complexes",
        "abs" => "abs",
        "lex" => "lex",
        "oo" => "oo",
        "int" => "int",
        "tuple" => "tuple",
        _ => "",
    }
}

/// Documented optional lookup without a temporary Python argument tuple.
/// Dynamic resolution preserves abi3-3.12 loading and its existing fallback.
pub(super) fn optional_attribute<'py>(
    object: &Bound<'py, PyAny>,
    name: &Bound<'py, pyo3::types::PyString>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    use pyo3::ffi;
    use std::sync::OnceLock;
    type Lookup = unsafe extern "C" fn(
        *mut ffi::PyObject,
        *mut ffi::PyObject,
        *mut *mut ffi::PyObject,
    ) -> std::ffi::c_int;
    static LOOKUP: OnceLock<Option<Lookup>> = OnceLock::new();
    let lookup = LOOKUP.get_or_init(|| {
        let library = adapter::type_watch::process_library()?;
        // Immutable runtime API; neither a binding nor private layout access.
        unsafe {
            library
                .get::<Lookup>(b"PyObject_GetOptionalAttr\0")
                .ok()
                .map(|v| *v)
        }
    });
    let Some(lookup) = lookup else {
        return crate::attr::getattr_opt(object, name);
    };
    let mut result = std::ptr::null_mut();
    // SAFETY: attached, live operands; success returns a new owned reference.
    match unsafe { lookup(object.as_ptr(), name.as_ptr(), &mut result) } {
        -1 => Err(PyErr::fetch(object.py())),
        0 => Ok(None),
        1 => unsafe { Bound::from_owned_ptr_or_err(object.py(), result) }.map(Some),
        _ => unreachable!("CPython optional attribute status"),
    }
}
