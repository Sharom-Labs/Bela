//! `sympy.ntheory.residue_ntheory` and `sympy.ntheory.modular`.

use crate::pyint::{Int, Ints};
use num_bigint::BigInt;
use pyo3::prelude::*;
use pyo3::types::PyList;
use bela_ntheory::residue as r;

use super::{ve, with_factor_cache};

#[pyfunction]
fn nt_primitive_root_prime_iter(p: Int) -> Ints<Vec<BigInt>> {
    Ints(with_factor_cache(|| r::primitive_root_prime_iter(&p)))
}

#[pyfunction]
fn nt_primitive_root_prime_power_iter(p: Int, e: u32) -> Ints<Vec<BigInt>> {
    Ints(with_factor_cache(|| {
        r::primitive_root_prime_power_iter(&p, e)
    }))
}

#[pyfunction]
fn nt_primitive_root_prime_power2_iter(p: Int, e: u32) -> Ints<Vec<BigInt>> {
    Ints(with_factor_cache(|| {
        r::primitive_root_prime_power2_iter(&p, e)
    }))
}

/// Bounded batches amortize the Python boundary without materializing the
/// complete root set or allocating BigInts for machine-word lift values.
#[pyclass]
struct PrimitiveRootBatches {
    roots: r::PrimitiveRootIter,
    batch_size: usize,
}

#[pymethods]
impl PrimitiveRootBatches {
    fn next_batch<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let batch = PyList::empty(py);
        // Deliver the first root without prefetching others, then amortize
        // full enumeration with geometrically growing, bounded batches.
        let size = self.batch_size;
        self.batch_size = (size * 4).min(256);
        for root in self.roots.by_ref().take(size) {
            match root {
                r::PrimitiveRootValue::Word(n) => batch.append(n)?,
                r::PrimitiveRootValue::Big(n) => batch.append(n)?,
            }
        }
        Ok(batch)
    }
}

#[pyfunction]
fn nt_primitive_root_iter(p: Int, e: u32, doubled: bool) -> PrimitiveRootBatches {
    PrimitiveRootBatches {
        roots: r::PrimitiveRootIter::new(p.0, e, doubled),
        batch_size: 1,
    }
}

#[pyfunction]
fn nt_sqrt_mod_prime_power(a: Int, p: Int, k: u64) -> Ints<Option<Vec<BigInt>>> {
    Ints(with_factor_cache(|| r::sqrt_mod_prime_power(&a, &p, k)))
}

#[pyfunction]
fn nt_nthroot_mod_prime_power(a: Int, n: Int, p: Int, k: u64) -> PyResult<Ints<Vec<BigInt>>> {
    with_factor_cache(|| r::nthroot_mod_prime_power(&a, &n, &p, k).map_err(ve)).map(Ints)
}

#[pyfunction]
fn nt_discrete_log_trial_mul(n: Int, a: Int, b: Int, order: Option<Int>) -> PyResult<Ints<BigInt>> {
    with_factor_cache(|| r::discrete_log_trial_mul(&n, &a, &b, order.as_deref()).map_err(ve))
        .map(Ints)
}

#[pyfunction]
fn nt_discrete_log_shanks_steps(
    n: Int,
    a: Int,
    b: Int,
    order: Option<Int>,
) -> PyResult<Ints<BigInt>> {
    with_factor_cache(|| r::discrete_log_shanks_steps(&n, &a, &b, order.as_deref()).map_err(ve))
        .map(Ints)
}

#[pyfunction]
fn nt_discrete_log_pollard_rho(
    n: Int,
    a: Int,
    b: Int,
    order: Option<Int>,
    retries: u64,
    rseed: u64,
) -> PyResult<Ints<BigInt>> {
    with_factor_cache(|| {
        r::discrete_log_pollard_rho(&n, &a, &b, order.as_deref(), retries, rseed).map_err(ve)
    })
    .map(Ints)
}

#[pyfunction]
fn nt_discrete_log_index_calculus(
    n: Int,
    a: Int,
    b: Int,
    order: Int,
    rseed: u64,
) -> PyResult<Ints<BigInt>> {
    with_factor_cache(|| r::discrete_log_index_calculus(&n, &a, &b, &order, rseed).map_err(ve))
        .map(Ints)
}

#[pyfunction]
fn nt_discrete_log_pohlig_hellman(
    n: Int,
    a: Int,
    b: Int,
    order: Option<Int>,
    order_factors: Option<Vec<(Int, u64)>>,
) -> PyResult<Ints<BigInt>> {
    let order_factors: Option<Vec<_>> =
        order_factors.map(|v| v.into_iter().map(|(p, e)| (p.0, e)).collect());
    with_factor_cache(|| {
        r::discrete_log_pohlig_hellman(&n, &a, &b, order.as_deref(), order_factors.as_deref())
            .map_err(ve)
    })
    .map(Ints)
}

#[pyfunction]
fn nt_linear_congruence(a: Int, b: Int, m: Int) -> Ints<Vec<BigInt>> {
    Ints(r::linear_congruence(&a, &b, &m))
}

#[pyfunction]
fn nt_binomial_mod_prime_power(n: Int, m: Int, p: Int, q: u64) -> Ints<BigInt> {
    Ints(with_factor_cache(|| {
        r::binomial_mod_prime_power(&n, &m, &p, q)
    }))
}

#[pyfunction]
fn nt_jacobi(m: Int, x: Int) -> PyResult<i32> {
    r::jacobi_symbol(&m, &x).map_err(ve)
}

#[pyfunction]
fn nt_legendre(a: Int, p: Int) -> PyResult<i32> {
    r::legendre_symbol(&a, &p).map_err(ve)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(nt_primitive_root_prime_iter, m)?)?;
    m.add_function(wrap_pyfunction!(nt_primitive_root_iter, m)?)?;
    m.add_function(wrap_pyfunction!(nt_primitive_root_prime_power_iter, m)?)?;
    m.add_function(wrap_pyfunction!(nt_primitive_root_prime_power2_iter, m)?)?;
    m.add_function(wrap_pyfunction!(nt_sqrt_mod_prime_power, m)?)?;
    m.add_function(wrap_pyfunction!(nt_nthroot_mod_prime_power, m)?)?;
    m.add_function(wrap_pyfunction!(nt_discrete_log_trial_mul, m)?)?;
    m.add_function(wrap_pyfunction!(nt_discrete_log_shanks_steps, m)?)?;
    m.add_function(wrap_pyfunction!(nt_discrete_log_pollard_rho, m)?)?;
    m.add_function(wrap_pyfunction!(nt_discrete_log_index_calculus, m)?)?;
    m.add_function(wrap_pyfunction!(nt_discrete_log_pohlig_hellman, m)?)?;
    m.add_function(wrap_pyfunction!(nt_linear_congruence, m)?)?;
    m.add_function(wrap_pyfunction!(nt_binomial_mod_prime_power, m)?)?;
    m.add_function(wrap_pyfunction!(nt_jacobi, m)?)?;
    m.add_function(wrap_pyfunction!(nt_legendre, m)?)?;
    Ok(())
}
