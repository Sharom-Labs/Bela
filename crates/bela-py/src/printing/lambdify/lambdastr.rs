//! Actual runtime imports and printer/class capture for the shared legacy
//! lambda source planner. Recursive frames recapture this environment.
use super::Names;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

/// Resolve the real printing callable, retaining this inspect module across
/// user predicate calls. This private adapter predates public lambdastr30.
fn lambdarepr<'py>(py: Python<'py>, printer: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if printer.is_none() {
        return py
            .import("sympy_bela.printing.lambdarepr")?
            .getattr("lambdarepr");
    }
    let inspect = py.import("inspect")?;
    if inspect
        .call_method1("isfunction", (printer,))?
        .is_truthy()?
    {
        return Ok(printer.clone());
    }
    if inspect.call_method1("isclass", (printer,))?.is_truthy()? {
        return printer.call0()?.getattr("doprint");
    }
    printer.getattr("doprint")
}
#[pyfunction]
fn core_import(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    Ok(py.import("sympy_bela.core")?.into_any())
}
#[pyfunction]
fn environment<'py>(py: Python<'py>, printer: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let n = Names::new(py)?;
    let repr = lambdarepr(py, printer)?;
    let import = pyo3::wrap_pyfunction!(core_import, py)?;
    (
        &n.basic,
        &n.expr,
        &n.dummy,
        &n.function,
        &n.derivative,
        &n.matrix_base,
        &n.sympify,
        repr,
        import,
    )
        .into_pyobject(py)
}

// Preserve the private compatibility function's original signature/docstring.
#[doc = bela_docs::sympy__utilities__lambdify__lambdastr!()]
#[pyfunction]
#[pyo3(signature = (args, expr, printer=None, dummify=None))]
pub(crate) fn _lambdastr<'py>(
    py: Python<'py>,
    args: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    printer: Option<&Bound<'py, PyAny>>,
    dummify: Option<bool>,
) -> PyResult<String> {
    let environment = pyo3::wrap_pyfunction!(environment, py)?;
    let args = (args, expr, printer, dummify, environment).into_pyobject(py)?;
    crate::native::call(py, "printing_pr4.legacy_lambdastr", &args, None)?.extract(py)
}
