//! Interpreter services, caches, printing, warnings and random state.

use super::{PyHost, py_err};
use crate::native as adapter;
use crate::native::convert::to_value;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use bela_core::{Context, Expr};
use bela_native::{NativeError, Value};

pub(super) fn clear_cache(host: &PyHost<'_>) -> Result<(), NativeError> {
    crate::node_state::clear_cache();
    crate::core::cache::clear_cacheit_caches(host.py).map_err(py_err)
}

pub(super) fn detach(host: &PyHost<'_>, f: &mut (dyn FnMut() + Send)) {
    host.py.detach(f)
}

pub(super) fn pollute(
    host: &PyHost<'_>,
    names: &[String],
    values: Vec<Value>,
) -> Result<(), NativeError> {
    // A native call has no frame of its own: frame 0 is the caller's.
    let globals = host
        .py
        .import("sys")
        .and_then(|s| s.call_method1("_getframe", (0,)))
        .and_then(|f| f.getattr("f_globals"))
        .map_err(py_err)?;
    for (n, v) in names.iter().zip(values) {
        let obj = adapter::convert::to_py(host.py, v, None).map_err(py_err)?;
        globals.set_item(n, obj).map_err(py_err)?;
    }
    Ok(())
}

pub(super) fn deprecation_warning(
    host: &PyHost<'_>,
    message: &str,
    since: &str,
    target: &str,
    stacklevel: i64,
) -> Result<(), NativeError> {
    let kw = PyDict::new(host.py);
    let r = (|| -> PyResult<()> {
        kw.set_item("deprecated_since_version", since)?;
        kw.set_item("active_deprecations_target", target)?;
        kw.set_item("stacklevel", stacklevel)?;
        crate::core::classes::deprecation_warning(host.py)?.call((message,), Some(&kw))?;
        Ok(())
    })();
    r.map_err(py_err)
}

pub(super) fn terminal_width(host: &PyHost<'_>) -> Result<i64, NativeError> {
    crate::printing::pretty::form::terminal_width(host.py).map_err(py_err)
}

pub(super) fn global_wrap_line(host: &PyHost<'_>) -> Result<Option<bool>, NativeError> {
    crate::printing::pretty::form::global_wrap_line(host.py).map_err(py_err)
}

pub(super) fn doprint(
    host: &PyHost<'_>,
    ctx: &Context,
    printer: &str,
    settings: &[(String, Value)],
    expr: &Value,
    assign_to: Option<&Value>,
) -> Result<Value, NativeError> {
    let py = host.py;
    // The default path: the shared native printers, as C prints.
    if let Some(v) =
        crate::printing::shared_doprint(py, host, ctx, printer, settings, expr, assign_to)?
    {
        return Ok(v);
    }
    let (module, class) = printer.rsplit_once('.').unwrap_or(("", printer));
    let module = crate::naming::sympy_module_path(module);
    let kw = PyDict::new(py);
    for (k, v) in settings {
        kw.set_item(k, host.obj(v)?).map_err(py_err)?;
    }
    let e = host.obj(expr)?;
    let lhs = assign_to.map(|a| host.obj(a)).transpose()?;
    let r = (|| -> PyResult<Bound<'_, PyAny>> {
        let p = py.import(module.as_ref())?.getattr(class)?.call1((kw,))?;
        let doprint = pyo3::intern!(py, "doprint");
        match class {
            // `pretty`'s `use_unicode` flag around the printing.
            "PrettyPrinter" => crate::printing::pretty::_pretty_doprint(&p, &e),
            "RustCodePrinter" => {
                let e = crate::printing::code::rust_init::_rust_prepare(&p, &e, true)?;
                p.call_method1(doprint, (e, lhs))
            }
            _ => match lhs {
                Some(a) => p.call_method1(doprint, (e, a)),
                None => p.call_method1(doprint, (e,)),
            },
        }
    })();
    to_value(&r.map_err(py_err)?).map_err(py_err)
}

pub(super) fn error_value(host: &PyHost<'_>, e: NativeError) -> Result<Value, NativeError> {
    let exc = adapter::error(host.py, e).into_value(host.py);
    to_value(exc.bind(host.py).as_any()).map_err(py_err)
}

pub(super) fn print_line(host: &PyHost<'_>, text: &str) -> Result<(), NativeError> {
    let py = host.py;
    py.import("builtins")
        .and_then(|b| b.getattr("print")?.call1((text,)))
        .map(|_| ())
        .map_err(py_err)
}

pub(super) fn global_assumptions(host: &PyHost<'_>) -> Result<Vec<Expr>, NativeError> {
    let g = host
        .py
        .import("sympy_bela.assumptions.assume")
        .and_then(|m| m.getattr("global_assumptions"))
        .map_err(py_err)?;
    if g.len().map_err(py_err)? == 0 {
        return Ok(Vec::new());
    }
    g.try_iter()
        .and_then(|it| it.map(|a| crate::require(&a?)).collect())
        .map_err(py_err)
}

pub(super) fn factor_hooks(
    _host: &PyHost<'_>,
) -> Option<Box<dyn bela_native::owned_scope::Scope>> {
    Some(crate::ntheory::factor_cache_hooks())
}

pub(super) fn has_units(_host: &PyHost<'_>) -> bool {
    true
}
