//! `sympy.polys.monomials`: monomials as exponent tuples
//! (`monomial_mul`, ...), the `Monomial` class, and `itermonomials`.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

fn tuple(py: Python<'_>, m: Vec<i64>) -> PyResult<Bound<'_, PyTuple>> {
    PyTuple::new(py, m)
}

/// `monomial_divides(A, B)`.
#[pyfunction]
fn monomial_divides(a: Vec<i64>, b: Vec<i64>) -> bool {
    a.iter().zip(&b).all(|(x, y)| x <= y)
}

fn fold(monoms: &Bound<'_, PyTuple>, f: fn(i64, i64) -> i64) -> PyResult<Vec<i64>> {
    let mut it = monoms.iter();
    let mut m: Vec<i64> = it
        .next()
        .ok_or_else(|| PyValueError::new_err("no monomials"))?
        .extract()?;
    for n in it {
        let n: Vec<i64> = n.extract()?;
        for (a, b) in m.iter_mut().zip(n) {
            *a = f(*a, b);
        }
    }
    Ok(m)
}

/// `monomial_max(*monoms)`.
#[pyfunction]
#[pyo3(signature = (*monoms))]
fn monomial_max<'py>(
    py: Python<'py>,
    monoms: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyTuple>> {
    tuple(py, fold(monoms, i64::max)?)
}

/// `monomial_min(*monoms)`.
#[pyfunction]
#[pyo3(signature = (*monoms))]
fn monomial_min<'py>(
    py: Python<'py>,
    monoms: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyTuple>> {
    tuple(py, fold(monoms, i64::min)?)
}

/// `monomial_count(V, N)`: `(V + N)! / V! / N!` as SymPy computes it.
#[pyfunction]
fn monomial_count<'py>(
    v: &Bound<'py, PyAny>,
    n: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = v.py();
    let factorial = py.import("sympy_bela.sympy")?.getattr("factorial")?;
    let num = factorial.call1((v.add(n)?,))?;
    num.div(factorial.call1((v,))?)?.div(factorial.call1((n,))?)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(monomial_divides, m)?)?;
    m.add_function(wrap_pyfunction!(monomial_max, m)?)?;
    m.add_function(wrap_pyfunction!(monomial_min, m)?)?;
    m.add_function(wrap_pyfunction!(monomial_count, m)?)?;
    crate::native::add_functions(m, &["itermonomials"])?;
    crate::native::monomial_views::register(m)?;
    super::monomial_ops::register(m)?;
    Ok(())
}
