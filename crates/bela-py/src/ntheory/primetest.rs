//! `sympy.ntheory.primetest`.

use crate::pyint::{Int, Ints};
use num_bigint::BigInt;
use pyo3::prelude::*;
use pyo3::types::PyInt;
use bela_ntheory::primetest as t;

use super::ve;

#[pyfunction]
fn nt_is_euler_pseudoprime(n: &Bound<'_, PyAny>, a: &Bound<'_, PyAny>) -> PyResult<bool> {
    // Exact built-in integers are immutable: a failed width probe may safely
    // fall back. Other numeric protocols must be extracted only once.
    if n.is_exact_instance_of::<PyInt>() && a.is_exact_instance_of::<PyInt>() {
        if let (Ok(n), Ok(a)) = (n.extract::<u64>(), a.extract::<u64>()) {
            return t::is_euler_pseudoprime_u64(n, a).map_err(ve);
        }
    }
    t::is_euler_pseudoprime(&n.extract::<Int>()?.0, &a.extract::<Int>()?.0).map_err(ve)
}

#[pyfunction]
fn nt_lucas_extrastrong_params(n: Int) -> Ints<(BigInt, BigInt, BigInt)> {
    Ints(t::lucas_extrastrong_params(&n))
}

#[pyfunction]
fn nt_lucas_lehmer(py: Python<'_>, p: u64) -> bool {
    py.detach(|| t::lucas_lehmer_primality_test(p))
}

#[pyfunction]
fn nt_mersenne_exponents() -> Vec<u64> {
    t::MERSENNE_PRIME_EXPONENTS.to_vec()
}

#[pyfunction]
fn nt_lucas_sequence(n: Int, p: Int, q: Int, k: Int) -> Ints<(BigInt, BigInt, BigInt)> {
    Ints(t::lucas_sequence(&n, &p, &q, &k))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(nt_is_euler_pseudoprime, m)?)?;
    m.add_function(wrap_pyfunction!(nt_lucas_extrastrong_params, m)?)?;
    m.add_function(wrap_pyfunction!(nt_lucas_lehmer, m)?)?;
    m.add_function(wrap_pyfunction!(nt_mersenne_exponents, m)?)?;
    m.add_function(wrap_pyfunction!(nt_lucas_sequence, m)?)?;
    Ok(())
}
