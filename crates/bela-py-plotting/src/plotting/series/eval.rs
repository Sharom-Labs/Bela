//! Numerical plotting protocols. Expressions use the native lambdify engine;
//! user callables and optional NumPy containers cross the Python boundary.
use pyo3::exceptions::{
    PyException, PyImportError, PyOverflowError, PyRuntimeError, PyZeroDivisionError,
};
use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyComplex, PyDict, PyList, PyTuple};

pub(crate) fn numpy(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    match PyModule::import(py, "numpy") {
        Ok(m) => Ok(m.into_any()),
        Err(e) if e.is_instance_of::<PyImportError>(py) => Ok(py.None().into_bound(py)),
        Err(e) => Err(e),
    }
}

fn vectorized<'py>(py: Python<'py>, f: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let fun = f.clone().unbind();
    let wrapper = PyCFunction::new_closure(
        py,
        None,
        None,
        move |args: &Bound<'_, PyTuple>, _: Option<&Bound<'_, PyDict>>| -> PyResult<Py<PyAny>> {
            let py = args.py();
            let f = args.get_item(0)?;
            let callargs = args.get_slice(1, args.len());
            match f
                .call1(callargs)
                .and_then(|v| py.get_type::<PyComplex>().call1((v,)))
            {
                Ok(v) => Ok(v.unbind()),
                Err(e)
                    if e.is_instance_of::<PyZeroDivisionError>(py)
                        || e.is_instance_of::<PyOverflowError>(py) =>
                {
                    let np = numpy(py)?;
                    Ok(py
                        .get_type::<PyComplex>()
                        .call1((np.getattr("nan")?, np.getattr("nan")?))?
                        .unbind())
                }
                Err(e) => Err(e),
            }
        },
    )?;
    // np.vectorize supplies the function as its first argument, just as the
    // source's vectorized wrapper_func(func, *args) does.
    let kw = PyDict::new(py);
    kw.set_item("otypes", PyList::new(py, [py.get_type::<PyComplex>()])?)?;
    let v = numpy(py)?
        .getattr("vectorize")?
        .call((wrapper,), Some(&kw))?;
    // Keep f alive in the returned partial; the first argument is not vectorized.
    PyModule::import(py, "functools")?
        .getattr("partial")?
        .call1((v, fun.bind(py)))
}

#[pyfunction(name = "_uniform_eval")]
#[pyo3(signature = (f1, f2, *args, modules=None, force_real_eval=false, has_sum=false))]
pub(crate) fn _plot_uniform_eval<'py>(
    f1: &Bound<'py, PyAny>,
    f2: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    modules: Option<&Bound<'py, PyAny>>,
    force_real_eval: bool,
    has_sum: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let _ = (force_real_eval, has_sum);
    let none = f1.py().None().into_bound(f1.py());
    let modules = modules.unwrap_or(&none);
    let py = f1.py();
    let fallback = |error: Option<PyErr>| -> PyResult<Bound<'py, PyAny>> {
        if f2.is_none() {
            // Source intentionally leaves its extra format expression unused.
            return Err(PyRuntimeError::new_err(if error.is_some() {
                "Impossible to evaluate the provided numerical functionbecause the following exception was raised:\n"
            } else {
                "Impossible to evaluate the provided numerical function."
            }));
        }
        if let Some(e) = error {
            if e.value(py).is_truthy()? {
                let module = if modules.is_truthy()? {
                    modules.str()?.to_str()?.to_owned()
                } else {
                    "NumPy/SciPy".into()
                };
                let msg = format!(
                    "The evaluation with {module} failed.\n{}: {}\nTrying to evaluate the expression with Sympy, but it might be a slow operation.",
                    e.get_type(py).name()?,
                    e.value(py).str()?
                );
                PyModule::import(py, "warnings")?.call_method1("warn", (msg,))?;
            }
        }
        vectorized(py, f2)?.call1(args)
    };
    if modules.eq("sympy")? {
        return fallback(None);
    }
    match vectorized(py, f1)?.call1(args) {
        Ok(v) => Ok(v),
        Err(e) if e.is_instance_of::<PyException>(py) => fallback(Some(e)),
        Err(e) => Err(e),
    }
}

#[pyfunction(name = "_adaptive_eval")]
pub(crate) fn _plot_adaptive_eval<'py>(
    f: &Bound<'py, PyAny>,
    x: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = f.py();
    // The source loads NumPy even when no NaN is needed.
    let np = numpy(py)?;
    let mut y = f.call1((x,))?;
    if y.is_instance(&PyModule::import(py, "sympy_bela.sympy")?.getattr("Expr")?)?
        && !y.getattr("is_Number")?.is_truthy()?
    {
        y = y.call_method0("evalf")?;
    }
    let y = py.get_type::<PyComplex>().call1((y,))?;
    // Deliberately not abs(imag): the source accepts negative imaginary parts.
    if y.getattr("imag")?.extract::<f64>()? > 1e-8 {
        np.getattr("nan")
    } else {
        y.getattr("real")
    }
}

#[pyfunction(name = "_get_wrapper_for_expr")]
pub(crate) fn _plot_expr_wrapper(ret: &Bound<'_, PyAny>) -> PyResult<&'static str> {
    for (name, wrapper) in [
        ("real", "re(%s)"),
        ("imag", "im(%s)"),
        ("abs", "abs(%s)"),
        ("arg", "arg(%s)"),
    ] {
        if ret.eq(name)? {
            return Ok(wrapper);
        }
    }
    Ok("%s")
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_plot_uniform_eval, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_adaptive_eval, m)?)?;
    m.add_function(wrap_pyfunction!(_plot_expr_wrapper, m)?)?;
    Ok(())
}
