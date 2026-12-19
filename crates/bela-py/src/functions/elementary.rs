//! Python signatures/value codecs for the shared elementary-function kernels.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

fn optional<'py>(py: Python<'py>, v: Option<&Bound<'py, PyAny>>) -> Bound<'py, PyAny> {
    v.cloned().unwrap_or_else(|| py.None().into_bound(py))
}
fn run<'py>(
    py: Python<'py>,
    op: &str,
    args: Vec<Bound<'py, PyAny>>,
    kw: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::call(py, op, &PyTuple::new(py, args)?, kw).map(|v| v.into_bound(py))
}
/// `transpose(m)` and `adjoint(m)`: a matrix argument is transposed (or
/// conjugate transposed) as a matrix, by the method the class names in
/// `_matrix_method`.
#[pyfunction]
#[pyo3(signature = (cls, *args, evaluate=None))]
fn matrix_aware_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        cls.py(),
        "slim_ca1_matrix_aware_new",
        vec![
            cls.as_any().clone(),
            args.as_any().clone(),
            optional(cls.py(), evaluate),
        ],
        None,
    )
}
/// `Min(*args)` and `Max(*args)`.
#[pyfunction]
#[pyo3(signature = (cls, *args, evaluate=None, **_assumptions))]
fn minmax_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
    _assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        cls.py(),
        "slim_ca1_minmax_new",
        vec![
            cls.as_any().clone(),
            args.as_any().clone(),
            optional(cls.py(), evaluate),
        ],
        None,
    )
}
/// `Min(...)._argset`: the arguments as a frozenset.
#[pyfunction]
fn argset<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    run(e.py(), "slim_ca1_argset", vec![e.clone()], None)
}

/// The comparisons of `floor`, `ceiling` (`strict=False`) and `frac`:
/// SymPy's rules for a rounding function against a number, else the
/// relational.
#[pyfunction]
fn round_cmp<'py>(
    e: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &str,
    strict: bool,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        e.py(),
        "slim_ca1_round_cmp",
        vec![
            e.clone(),
            other.clone(),
            op.into_pyobject(e.py())?.into_any(),
            strict.into_pyobject(e.py())?.to_owned().into_any(),
        ],
        None,
    )
}
/// `log(arg, base=None, evaluate=None)`: with a base, `log(arg)/log(base)`
/// as SymPy's `log.eval` simplifies it.
#[pyfunction]
#[pyo3(signature = (cls, arg, base=None, evaluate=None))]
fn log_new<'py>(
    cls: &Bound<'py, PyType>,
    arg: &Bound<'py, PyAny>,
    base: Option<&Bound<'py, PyAny>>,
    evaluate: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        cls.py(),
        "slim_ca1_log_new",
        vec![
            cls.as_any().clone(),
            arg.clone(),
            optional(cls.py(), base),
            optional(cls.py(), evaluate),
        ],
        None,
    )
}
/// `Piecewise(*(expr, cond), evaluate=None)`: the pairs up to the first
/// true condition, without the false ones.
#[pyfunction]
#[pyo3(signature = (cls, *args, **options))]
fn piecewise_new<'py>(
    cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        cls.py(),
        "slim_ca1_piecewise_new",
        vec![
            cls.clone(),
            args.as_any().clone(),
            optional(cls.py(), options.map(Bound::as_any)),
        ],
        None,
    )
}
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "piecewise_intervals",
        crate::native::function(m.as_any(), "_adapter.ar2.piecewise_intervals")?,
    )?;
    m.add_function(wrap_pyfunction!(matrix_aware_new, m)?)?;
    m.add_function(wrap_pyfunction!(minmax_new, m)?)?;
    m.add_function(wrap_pyfunction!(argset, m)?)?;
    m.add(
        "sign_doit",
        crate::native::function(m.as_any(), "_adapter.ar2.sign_doit")?,
    )?;
    m.add_function(wrap_pyfunction!(round_cmp, m)?)?;
    m.add(
        "exp_instancecheck",
        crate::native::function(m.as_any(), "_adapter.ar2.exp_instancecheck")?,
    )?;
    m.add_function(wrap_pyfunction!(log_new, m)?)?;
    m.add(
        "expr_cond_pair_new",
        crate::native::function(m.as_any(), "_adapter.ar2.expr_cond_pair_new")?,
    )?;
    m.add_function(wrap_pyfunction!(piecewise_new, m)?)?;
    Ok(())
}
