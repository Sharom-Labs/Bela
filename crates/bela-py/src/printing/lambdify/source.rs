//! Runtime printer/class capture and transport to the shared source planner.
//! No source construction or substitution policy lives in this adapter.
use super::Names;
use pyo3::prelude::*;

/// `_EvaluatorPrinter(printer, dummify).doprint(funcname, args, expr,
/// cses=cses)`.
#[pyfunction]
#[pyo3(signature = (funcname, args, expr, printer, dummify=false, cses=None))]
pub(crate) fn _lambdify_source<'py>(
    py: Python<'py>,
    funcname: &str,
    args: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    printer: &Bound<'py, PyAny>,
    dummify: bool,
    cses: Option<&Bound<'py, PyAny>>,
) -> PyResult<String> {
    let lambda = py
        .import("sympy_bela.printing.lambdarepr")?
        .getattr("LambdaPrinter")?;
    let inspect = py.import("inspect")?;
    let printer = if printer.is_none() {
        lambda.call0()?
    } else {
        printer.clone()
    };
    let exprrepr = if inspect
        .call_method1("isfunction", (&printer,))?
        .is_truthy()?
        || crate::native::native_function(&printer).is_some()
    {
        printer
    } else {
        let printer = if inspect.call_method1("isclass", (&printer,))?.is_truthy()? {
            printer.call0()?
        } else {
            printer
        };
        printer.getattr("doprint")?
    };
    let n = Names::new(py)?;
    let argrepr = lambda.call0()?.getattr("doprint")?;
    let storage_iter = pyo3::wrap_pyfunction!(crate::native::builtin_dict_storage_iterator, py)?;
    let bindings = (
        &exprrepr,
        &argrepr,
        &n.basic,
        &n.expr,
        &n.dummy,
        &n.function,
        &n.derivative,
        &n.matrix_base,
        &n.sympify,
        storage_iter,
    )
        .into_pyobject(py)?;
    let args = (funcname, args, expr, py.None(), dummify, cses, bindings).into_pyobject(py)?;
    crate::native::call(py, "printing_pr4.source", &args, None)?.extract(py)
}
