//! `sympy.ntheory.generate`.

use crate::pyint::{Int, Ints};
use num_bigint::BigInt;
use pyo3::prelude::*;
use bela_ntheory::generate as g;

#[pyfunction]
fn nt_primepi(py: Python<'_>, n: Int) -> PyResult<Ints<BigInt>> {
    py.detach(|| g::primepi(&n))
        .map(Ints)
        .map_err(pyo3::exceptions::PyMemoryError::new_err)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(nt_primepi, m)?)?;
    super::sieve::register(m)?;
    Ok(())
}
