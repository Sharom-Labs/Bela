//! Signatures and retained-value codecs for shared special-function kernels.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

fn optional<'py>(py: Python<'py>, v: Option<&Bound<'py, PyAny>>) -> Bound<'py, PyAny> {
    v.cloned().unwrap_or_else(|| py.None().into_bound(py))
}
fn run<'py>(
    py: Python<'py>,
    op: &str,
    args: Vec<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::call(py, op, &PyTuple::new(py, args)?, None).map(|v| v.into_bound(py))
}
/// `Heaviside(arg, H0=1/2)`.
#[pyfunction]
#[pyo3(signature = (cls, arg, H0=None, **options))]
#[allow(non_snake_case)]
fn heaviside_new<'py>(
    cls: &Bound<'py, PyType>,
    arg: &Bound<'py, PyAny>,
    H0: Option<&Bound<'py, PyAny>>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        cls.py(),
        "slim_ca1_heaviside_new",
        vec![
            cls.as_any().clone(),
            arg.clone(),
            optional(cls.py(), H0),
            optional(cls.py(), options.map(Bound::as_any)),
        ],
    )
}
/// `Heaviside(x, H0).pargs`: the arguments without the default `H0`.
#[pyfunction]
fn heaviside_pargs<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    run(e.py(), "slim_ca1_heaviside_pargs", vec![e.clone()])
}

/// `RisingFactorial(x, k)` and `FallingFactorial(x, k)`: of a `Poly` `x`
/// and an integer `k`, the product of its shifted copies.
#[pyfunction]
#[pyo3(signature = (cls, x, k, **options))]
fn pochhammer_new<'py>(
    cls: &Bound<'py, PyType>,
    x: &Bound<'py, PyAny>,
    k: &Bound<'py, PyAny>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        cls.py(),
        "slim_ca1_pochhammer_new",
        vec![
            cls.as_any().clone(),
            x.clone(),
            k.clone(),
            optional(cls.py(), options.map(Bound::as_any)),
        ],
    )
}
/// `zeta(s, a=None)`, `beta(x, y=None)`, `harmonic(n, m=None)`: one
/// argument when the second is None.
#[pyfunction]
#[pyo3(signature = (cls, a, b=None, **options))]
fn optional_new<'py>(
    cls: &Bound<'py, PyType>,
    a: &Bound<'py, PyAny>,
    b: Option<&Bound<'py, PyAny>>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    run(
        cls.py(),
        "slim_ca1_optional_new",
        vec![
            cls.as_any().clone(),
            a.clone(),
            optional(cls.py(), b),
            optional(cls.py(), options.map(Bound::as_any)),
        ],
    )
}
/// `harmonic(n, m)._eval_rewrite_as_<target>(n, m)` for the targets
/// `Sum`, `polygamma`, `digamma`, `trigamma`, `zeta` and `tractable`.
#[pyfunction]
#[pyo3(signature = (e, target, n, m=None))]
fn harmonic_rewrite<'py>(
    e: &Bound<'py, PyAny>,
    target: &str,
    n: &Bound<'py, PyAny>,
    m: Option<&Bound<'py, PyAny>>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    run(
        e.py(),
        "slim_ca1_harmonic_rewrite",
        vec![
            e.clone(),
            target.into_pyobject(e.py())?.into_any(),
            n.clone(),
            optional(e.py(), m),
        ],
    )?
    .extract()
    .map_err(Into::into)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(heaviside_new, m)?)?;
    m.add_function(wrap_pyfunction!(heaviside_pargs, m)?)?;
    m.add_function(wrap_pyfunction!(pochhammer_new, m)?)?;
    m.add_function(wrap_pyfunction!(optional_new, m)?)?;
    m.add(
        "index_fdiff",
        crate::native::function(m.as_any(), "_adapter.ar2.index_fdiff")?,
    )?;
    m.add_function(wrap_pyfunction!(harmonic_rewrite, m)?)?;
    Ok(())
}
