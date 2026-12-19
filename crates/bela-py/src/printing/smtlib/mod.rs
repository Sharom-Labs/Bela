//! Python class dispatch and callbacks; SMT tables/rules live in native kernels.
use super::native::{self, Raised};
use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyInt, PyString, PyType};
use bela_core::Expr;
use bela_native::Ctx;
use bela_native::ops::slim_pr3_smtlib as shared;

pub(super) fn hook_for<'py>(
    printer: &Bound<'py, PyAny>,
    exprs: &[Expr],
    raised: &Raised,
) -> PyResult<Option<bela_core::display::StrHook<'py>>> {
    let o = native::overrides(&printer.get_type())?;
    for e in exprs {
        if native::needs_hook(printer, e, o)? {
            return Ok(Some(native::node_hook(printer.clone(), raised.clone())));
        }
    }
    Ok(None)
}
fn print_native(
    printer: &Bound<'_, PyAny>,
    e: &Expr,
    level: i64,
    method: Option<&str>,
) -> PyResult<String> {
    let host = crate::native::PyHost::new(printer.py());
    let c = Ctx::new(crate::ctx(), &host);
    let object = crate::native::convert::retained_value(printer);
    let state = shared::state(&c, &object).map_err(|e| crate::native::error(printer.py(), e))?;
    let raised: Raised = Default::default();
    let hook = hook_for(printer, std::slice::from_ref(e), &raised)?;
    let result = shared::print_state(&c, state, e, level, method, hook);
    if let Some(err) = raised.borrow_mut().take() {
        return Err(err);
    }
    crate::take_callback_error()?;
    result.map_err(|e| crate::native::error(printer.py(), e))
}
pub(crate) fn print_py<'py>(
    printer: &Bound<'py, PyAny>,
    e: &Expr,
    level: i64,
) -> PyResult<Bound<'py, PyAny>> {
    Ok(PyString::new(printer.py(), &print_native(printer, e, level, None)?).into_any())
}
pub(crate) fn call<'py>(
    name: &str,
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = printer.py();
    let Some(e) = native::native_expr(expr) else {
        let s = match name {
            "int" if expr.is_instance_of::<PyInt>() => expr.str()?.to_string(),
            "float" if expr.is_instance_of::<PyFloat>() => {
                print_native(printer, &crate::require(expr)?, level_of(printer)?, None)?
            }
            "UndefinedFunction" if expr.is_instance_of::<PyType>() => {
                let n: String = expr.getattr("__name__")?.extract()?;
                let host = crate::native::PyHost::new(py);
                shared::checked_name(&Ctx::new(crate::ctx(), &host), &n)
                    .map_err(|e| crate::native::error(py, e))?
            }
            _ => return Ok(None),
        };
        return Ok(Some(PyString::new(py, &s).into_any()));
    };
    Ok(Some(
        PyString::new(
            py,
            &print_native(printer, &e, level_of(printer)? - 1, Some(name))?,
        )
        .into_any(),
    ))
}
fn level_of(printer: &Bound<'_, PyAny>) -> PyResult<i64> {
    printer.getattr("_print_level")?.extract()
}
