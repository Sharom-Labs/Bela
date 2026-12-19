//! The module functions of `sympy.core.function` beyond the classes:
//! `rcall`'s recursion and `func_name` (`count_ops` and the `expand_<hint>`
//! shorthands are shared native operations).

use pyo3::prelude::*;
use pyo3::types::PyTuple;

#[pyfunction]
fn _recursive_call<'py>(
    expr: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = expr.py();
    let values: Vec<_> = std::iter::once(expr.clone()).chain(args.iter()).collect();
    let args = PyTuple::new(py, values)?;
    crate::native::call(py, "Basic.rcall", &args, None).map(|value| value.into_bound(py))
}

/// SymPy's `func_name(x)`: the name of `x.func` (or `x`, or its class).
#[pyfunction]
pub(crate) fn _func_name(x: &Bound<'_, PyAny>) -> PyResult<String> {
    crate::native::slim_co2::operation(x.py(), "_core_func_name", [x.clone()], None)?.extract()
}

/// The coefficient-sign predicate used by SymPy's printer helpers.
#[pyfunction]
fn _coeff_isneg(a: &Bound<'_, PyAny>) -> PyResult<bool> {
    // MatMul's coefficient may itself be a scalar Mul.
    let coefficient = if a.getattr("is_MatMul")?.is_truthy()? {
        a.getattr("args")?.get_item(0)?
    } else {
        a.clone()
    };
    let expression = crate::require(&coefficient)?;
    Ok(expression.context().coeff_isneg(&expression))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_recursive_call, m)?)?;
    m.add_function(wrap_pyfunction!(_func_name, m)?)?;
    m.add_function(wrap_pyfunction!(_coeff_isneg, m)?)?;
    crate::native::add_functions(
        m,
        &[
            "expand_trig",
            "expand_mul",
            "expand_multinomial",
            "expand_complex",
            "expand_power_exp",
            "expand_power_base",
            "expand_func",
            "expand_log",
        ],
    )?;
    Ok(())
}
