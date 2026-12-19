//! Descriptor-aware Python method lookup and callback dispatch.

use super::{PyHost, py_err};
use crate::native as adapter;
use crate::native::convert::to_value;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use bela_native::{Host, NativeError, Value};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub(super) fn call_object(
    host: &PyHost<'_>,
    function: &Value,
    args: Vec<Value>,
) -> Result<Value, NativeError> {
    let args = args
        .iter()
        .map(|value| host.obj(value))
        .collect::<Result<Vec<_>, _>>()?;
    // Preserve argument conversion before callable conversion. Only the
    // transport tuple is omitted; ordinary vectorcall still selects __call__.
    positional_call(&host.obj(function)?, &args)
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn positional_call<'py>(
    function: &Bound<'py, PyAny>,
    args: &[Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    match args {
        [] => function.call0(),
        [arg] => function.call1((arg,)),
        [first, second] => function.call1((first, second)),
        _ => {
            let pointers: Vec<_> = args.iter().map(Bound::as_ptr).collect();
            // SAFETY: the caller pins the function and every argument. This
            // documented API preserves the live callable's normal call slot.
            unsafe {
                Bound::from_owned_ptr_or_err(
                    function.py(),
                    pyo3::ffi::PyObject_Vectorcall(
                        function.as_ptr(),
                        pointers.as_ptr(),
                        pointers.len(),
                        std::ptr::null_mut(),
                    ),
                )
            }
        }
    }
}

/// Same runtime primitive as `call_object`, with expanded keyword pairs.
/// It intentionally does not project the returned object into a native snapshot.
pub(super) fn call_object_kw(
    host: &PyHost<'_>,
    function: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    let args = args
        .iter()
        .map(|v| host.obj(v))
        .collect::<Result<Vec<_>, _>>()?;
    let args = PyTuple::new(host.py, args).map_err(py_err)?;
    let kw = PyDict::new(host.py);
    for (key, value) in kwargs {
        kw.set_item(key, host.obj(&value)?).map_err(py_err)?;
    }
    host.obj(function)?
        .call(args, Some(&kw))
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

pub(super) fn get_method(host: &PyHost<'_>, v: &Value, name: &str) -> Result<Value, NativeError> {
    let m = host.obj(v)?.getattr(host.name(name)).map_err(py_err)?;
    Ok(Value::Foreign(std::sync::Arc::new(
        adapter::convert::PyObj(m.unbind()),
    )))
}

pub(super) fn call_kw(
    host: &PyHost<'_>,
    f: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    let context = bela_native::Ctx::new(bela_core::Context::global(), host);
    if let Value::ClassIdentity(class) = f {
        return bela_native::class_identity::Identity::construct(class, &context, &args, &kwargs);
    }
    if let Some(result) = bela_native::call_predicate(&context, f, &args, &kwargs) {
        return result;
    }
    to_value(&call_result(host, f, args, kwargs)?).map_err(py_err)
}

pub(super) fn call_kw_preserving(
    host: &PyHost<'_>,
    f: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    Ok(adapter::free_groups::raw(call_result(
        host, f, args, kwargs,
    )?))
}

/// Interpreter-only frame plumbing for helpers that address their caller's
/// caller. The trampoline performs no operation selection or argument policy.
pub(super) fn call_kw_source_frame(
    host: &PyHost<'_>,
    function: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    static FRAME: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    let invoke = FRAME
        .get_or_try_init(host.py, || -> PyResult<Py<PyAny>> {
            let module = pyo3::types::PyModule::from_code(
                host.py,
                c"def invoke(function, args, kwargs):\n    return function(*args, **kwargs)\n",
                c"<native source call>",
                c"_native_source_frame",
            )?;
            Ok(module.getattr("invoke")?.unbind())
        })
        .map_err(py_err)?;
    let args = args
        .iter()
        .map(|value| host.obj(value))
        .collect::<Result<Vec<_>, _>>()?;
    let args = PyTuple::new(host.py, args).map_err(py_err)?;
    let kw = PyDict::new(host.py);
    for (name, value) in kwargs {
        kw.set_item(name, host.obj(&value)?).map_err(py_err)?;
    }
    invoke
        .bind(host.py)
        .call1((host.obj(function)?, args, kw))
        .map(adapter::free_groups::raw)
        .map_err(py_err)
}

fn call_result<'py>(
    host: &PyHost<'py>,
    f: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Bound<'py, PyAny>, NativeError> {
    let f = host.obj(f)?;
    // The common composition calls have zero or one argument and no keywords.
    // Rust tuples use CPython vectorcall; an owned PyTuple plus an empty kwargs
    // dictionary needlessly allocates at every such host boundary.
    if kwargs.is_empty() {
        match args.as_slice() {
            [] => return f.call0().map_err(py_err),
            [value] => return f.call1((host.obj(value)?,)).map_err(py_err),
            [first, second] => {
                return f
                    .call1((host.obj(first)?, host.obj(second)?))
                    .map_err(py_err);
            }
            _ => {}
        }
    }
    let args = args
        .iter()
        .map(|a| host.obj(a))
        .collect::<Result<Vec<_>, _>>()?;
    let kw = PyDict::new(host.py);
    for (k, x) in &kwargs {
        kw.set_item(k, host.obj(x)?).map_err(py_err)?;
    }
    let args = PyTuple::new(host.py, args).map_err(py_err)?;
    f.call(args, Some(&kw)).map_err(py_err)
}

pub(super) fn overrides(host: &PyHost<'_>, v: &Value, name: &str) -> bool {
    if name == "is_zero" {
        let dense = match v {
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_polys::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            Value::Foreign(_) => host
                .obj(v)
                .is_ok_and(|obj| obj.cast_exact::<crate::polys::polyclasses::PyDMP>().is_ok()),
            _ => false,
        };
        if dense {
            return !crate::polys::polyclasses::default_dmp_is_zero(host.py);
        }
    }
    if let Some(module) = bela_native_polys::models::transport::agca_module(&(v))
        && matches!(name, "is_full_module" | "is_zero")
    {
        let class = crate::polys::agca::modules::module_type(host.py, module);
        if !crate::polys::agca::default_getattro(&class, false) {
            return true;
        }
        let key = if name == "is_zero" {
            "module_zero"
        } else {
            "module_full"
        };
        return !crate::polys::agca::default_member(host.py, &class, name, key);
    }
    // A number or an `Add`/`Mul`/`Pow` without a live object: its
    // registered class decides, without making the object.
    if let Value::Expr(e) = v
        && matches!(
            e.node(),
            bela_core::Node::Number(_)
                | bela_core::Node::Special(_)
                | bela_core::Node::Add(_)
                | bela_core::Node::Mul(_)
                | bela_core::Node::Pow(_)
        )
        && crate::wrappers::cached(host.py, e).is_none()
        && let Some(cls) =
            crate::wrappers::registered_class(host.py, bela_core::order::class_name(e))
    {
        return match cls.getattr(host.name(name)) {
            Ok(m) => !adapter::is_native_method(&m),
            Err(_) => true,
        };
    }
    if match &(v) {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    } {
        if !crate::polys::polyclasses::default_dmp_getattro(host.py) {
            return true;
        }
        return match host
            .py
            .get_type::<crate::polys::polyclasses::PyDMP>()
            .getattr(host.name(name))
        {
            Ok(member) => !adapter::is_native_method(&member),
            Err(_) => true,
        };
    }
    let Ok(o) = host.obj(v) else { return true };
    if o.cast_exact::<crate::polys::polyclasses::PyDMP>().is_ok()
        && !crate::polys::polyclasses::default_dmp_getattro(host.py)
    {
        return true;
    }
    // Physics query receivers have live per-instance dictionaries. A method
    // stored there shadows even a native descriptor on the registered class.
    // Read metadata only; never invoke a default mathematical method here.
    if let Ok(e) = o.cast::<crate::PyExpr>()
        && matches!(
            e.get().inner.node(),
            bela_core::Node::Compound(
                bela_core::Compound::Ext(bela_core::ext::ExtHead {
                    family: bela_core::ext::families::UNITS,
                    ..
                }) | bela_core::Compound::Ext(bela_core::ext::ExtHead {
                    family: bela_core::ext::families::CONTROL,
                    ..
                }),
                _
            )
        )
        && let Ok(dict) = o.getattr("__dict__")
        && let Ok(dict) = dict.cast::<PyDict>()
        && dict.contains(host.name(name)).unwrap_or(false)
    {
        return true;
    }
    match o.get_type().getattr(host.name(name)) {
        Ok(m) => !adapter::is_native_method(&m),
        Err(_) => true,
    }
}

pub(super) fn call_method(
    host: &PyHost<'_>,
    v: &Value,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    let r = method_result(host, v, name, args, kwargs)?;
    host.returned.borrow_mut().push(r.clone().unbind());
    to_value(&r).map_err(py_err)
}

pub(super) fn call_method_preserving(
    host: &PyHost<'_>,
    v: &Value,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    Ok(adapter::free_groups::raw(method_result(
        host, v, name, args, kwargs,
    )?))
}

fn method_result<'py>(
    host: &PyHost<'py>,
    v: &Value,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Bound<'py, PyAny>, NativeError> {
    // A native method can re-enter the adapter through a Python method
    // callback. Guard this crossing, rather than charging leaf vectorcalls.
    struct Recursion;
    impl Drop for Recursion {
        fn drop(&mut self) {
            unsafe { pyo3::ffi::Py_LeaveRecursiveCall() };
        }
    }
    if unsafe { pyo3::ffi::Py_EnterRecursiveCall(c" while calling a native method".as_ptr()) } != 0
    {
        return Err(py_err(PyErr::fetch(host.py)));
    }
    let _recursion = Recursion;
    let o = host.obj(v)?;
    let name = host.name(name);
    // Match call_result's vectorcall path. Convert arguments before method
    // lookup, as on the general path, without allocating empty keyword dicts.
    if kwargs.is_empty() {
        match args.as_slice() {
            [] => return o.call_method0(&name).map_err(py_err),
            [value] => return o.call_method1(&name, (host.obj(value)?,)).map_err(py_err),
            [first, second] => {
                return o
                    .call_method1(&name, (host.obj(first)?, host.obj(second)?))
                    .map_err(py_err);
            }
            _ => {}
        }
    }
    let args = args
        .iter()
        .map(|a| host.obj(a))
        .collect::<Result<Vec<_>, _>>()?;
    let kw = PyDict::new(host.py);
    for (k, x) in &kwargs {
        kw.set_item(k, host.obj(x)?).map_err(py_err)?;
    }
    let args = PyTuple::new(host.py, args).map_err(py_err)?;
    o.call_method(&name, args, Some(&kw)).map_err(py_err)
}

pub(super) fn call_method_verbatim(
    host: &PyHost<'_>,
    v: &Value,
    name: &str,
) -> Result<Value, NativeError> {
    let result = host.obj(v)?.call_method0(name).map_err(py_err)?;
    Ok(Value::Foreign(std::sync::Arc::new(
        adapter::convert::PyObj(result.unbind()),
    )))
}

pub(super) fn callable_parameters(
    host: &PyHost<'_>,
    f: &Value,
) -> Result<Option<bela_native::ParamSpec>, NativeError> {
    use bela_native::ParamSpec;
    let o = host.obj(f)?;
    if !o.is_callable() {
        return Ok(None);
    }
    let py = host.py;
    let r = (|| -> PyResult<ParamSpec> {
        // `getattr(f, 'nargs', {})`
        let nargs = match o.getattr(pyo3::intern!(py, "nargs")) {
            Ok(n) => Some(n),
            Err(e) if e.is_instance_of::<pyo3::exceptions::PyAttributeError>(py) => None,
            Err(e) => return Err(e),
        };
        if let Some(n) = nargs
            && n.is_truthy()?
        {
            if n.len()? != 1 {
                return Err(pyo3::exceptions::PyNotImplementedError::new_err(
                    bela_native::IMAGESET_NARGS_MESSAGE,
                ));
            }
            let count = n.getattr(pyo3::intern!(py, "args"))?.get_item(0)?;
            return Ok(ParamSpec::Nargs(count.extract()?));
        }
        let params = py
            .import("inspect")?
            .getattr("signature")?
            .call1((&o,))?
            .getattr("parameters")?;
        let names = params
            .try_iter()?
            .map(|k| k?.extract::<String>())
            .collect::<PyResult<Vec<_>>>()?;
        Ok(ParamSpec::Names(names))
    })();
    r.map(Some).map_err(py_err)
}

/// A native pattern API callback: expressions go to Python as native views.
pub(super) fn call_native_callback(
    host: &PyHost<'_>,
    f: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    let view = |v: Value| crate::native::convert::to_native_view(host.py, v).map_err(py_err);
    let f = host.obj(f)?;
    let args = args.into_iter().map(view).collect::<Result<Vec<_>, _>>()?;
    let keywords = pyo3::types::PyDict::new(host.py);
    for (name, value) in kwargs {
        keywords.set_item(name, view(value)?).map_err(py_err)?;
    }
    let r = f
        .call(
            PyTuple::new(host.py, args).map_err(py_err)?,
            Some(&keywords),
        )
        .map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn call(host: &PyHost<'_>, f: &Value, args: Vec<Value>) -> Result<Value, NativeError> {
    let context = bela_native::Ctx::new(bela_core::Context::global(), host);
    if let Value::ClassIdentity(class) = f {
        return bela_native::class_identity::Identity::construct(class, &context, &args, &[]);
    }
    if let Some(result) = bela_native::call_predicate(&context, f, &args, &[]) {
        return result;
    }
    let f = host.obj(f)?;
    let args = args
        .iter()
        .map(|a| host.obj(a))
        .collect::<Result<Vec<_>, _>>()?;
    let r = f
        .call1(PyTuple::new(host.py, args).map_err(py_err)?)
        .map_err(py_err)?;
    let v = to_value(&r).map_err(py_err)?;
    if matches!(v, Value::Expr(_)) {
        host.returned.borrow_mut().push(r.unbind());
    }
    Ok(v)
}

/// A native API callback: expressions go to Python as native views.
pub(super) fn call_native_view(
    host: &PyHost<'_>,
    f: &Value,
    args: Vec<Value>,
) -> Result<Value, NativeError> {
    let f = host.obj(f)?;
    let args = args
        .into_iter()
        .map(|a| crate::native::convert::to_native_view(host.py, a))
        .collect::<PyResult<Vec<_>>>()
        .map_err(py_err)?;
    let r = f
        .call1(PyTuple::new(host.py, args).map_err(py_err)?)
        .map_err(py_err)?;
    to_value(&r).map_err(py_err)
}

pub(super) fn get_attr(host: &PyHost<'_>, v: &Value, name: &str) -> Result<Value, NativeError> {
    if let Value::RuntimeObject(o) = v {
        return o.attribute(name);
    }
    let object = host.obj(v)?;
    let result = crate::polys::agca::stored_field(&object, name)
        .unwrap_or_else(|| object.getattr(host.name(name)))
        .map_err(py_err)?;
    let value = to_value(&result).map_err(py_err)?;
    host.returned.borrow_mut().push(result.unbind());
    Ok(value)
}

pub(super) fn op_attribute(
    host: &PyHost<'_>,
    op: &'static bela_native::Op,
    name: &str,
) -> Result<Option<Value>, NativeError> {
    match adapter::op_attribute(host.py, op, name).map_err(py_err)? {
        Some(o) => adapter::convert::to_value(&o).map(Some).map_err(py_err),
        None => Ok(None),
    }
}

pub(super) fn call_function(
    host: &PyHost<'_>,
    module: &str,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, NativeError> {
    let f = super::module_cache::resolve(host, module, true)
        .and_then(|m| m.getattr(host.name(name)))
        .map_err(py_err)?;
    let f = Value::Foreign(std::sync::Arc::new(adapter::convert::PyObj(f.unbind())));
    host.call_kw(&f, args, kwargs)
}
