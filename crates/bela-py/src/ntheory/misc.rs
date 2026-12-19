//! The smaller `sympy.ntheory` submodules: `continued_fraction`,
//! `multinomial`, `partitions_`, `bbp_pi` and `ecm`
//! (`qs` is in its own file).

use num_bigint::BigInt;
use pyo3::prelude::*;
use bela_ntheory::{ecm, partitions};

use super::ve;
use crate::pyint::{Int, Ints};

/// Python-integer modular power using the shared exact Rust kernel.
#[pyfunction]
fn nt_pow_mod(base: Int, exponent: Int, modulus: Int) -> PyResult<Ints<BigInt>> {
    if *modulus == BigInt::from(0) {
        return Err(ve("pow() 3rd argument cannot be 0".into()));
    }
    bela_ntheory::util::pow_mod(&base, &exponent, &modulus)
        .map(Ints)
        .ok_or_else(|| ve("base is not invertible for the given modulus".into()))
}

#[pyfunction]
fn nt_partition(py: Python<'_>, n: i64) -> PyResult<Ints<BigInt>> {
    py.detach(|| partitions::partition(n)).map_err(ve).map(Ints)
}

#[pyfunction]
fn nt_partition_rec(n: usize) -> Ints<BigInt> {
    Ints(partitions::partition_rec(n))
}

#[pyfunction]
fn nt_ecm_one_factor(n: Int, b1: u64, b2: u64, max_curve: u64, seed: Int) -> Ints<Option<BigInt>> {
    Ints(ecm::ecm_one_factor(&n, b1, b2, max_curve, &seed))
}

type Pt = (Int, Int);

#[pyfunction]
fn nt_ecm_add(p: Pt, q: Pt, diff: Pt, a24: Int, modulus: Int) -> Pt {
    let mk = |(x, z): Pt| ecm::Point::new(x.0, z.0, a24.0.clone(), modulus.0.clone());
    let r = mk(p).add(&mk(q), &mk(diff));
    (Int(r.x), Int(r.z))
}

#[pyfunction]
fn nt_ecm_double(p: Pt, a24: Int, modulus: Int) -> Pt {
    let r = ecm::Point::new(p.0.0, p.1.0, a24.0, modulus.0).double();
    (Int(r.x), Int(r.z))
}

#[pyfunction]
fn nt_ecm_ladder(p: Pt, a24: Int, modulus: Int, k: Int) -> Pt {
    let r = ecm::Point::new(p.0.0, p.1.0, a24.0, modulus.0).mont_ladder(&k);
    (Int(r.x), Int(r.z))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(nt_pow_mod, m)?)?;
    m.add_function(wrap_pyfunction!(nt_partition, m)?)?;
    m.add_function(wrap_pyfunction!(nt_partition_rec, m)?)?;
    m.add_function(wrap_pyfunction!(nt_ecm_one_factor, m)?)?;
    m.add_function(wrap_pyfunction!(nt_ecm_add, m)?)?;
    m.add_function(wrap_pyfunction!(nt_ecm_double, m)?)?;
    m.add_function(wrap_pyfunction!(nt_ecm_ladder, m)?)?;
    Ok(())
}
