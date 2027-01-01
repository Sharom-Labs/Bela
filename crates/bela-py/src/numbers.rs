//! Bindings for the integer kernels of
//! `sympy_bela.functions.combinatorial.numbers`: the counting functions of
//! `nC`, `nP`, `nT`, `nD` and `stirling`, and the number-theory kernels of
//! `kronecker_symbol`, `udivisor_sigma` and the Carmichael numbers.

use bela_core::comb_count as cc;
use bela_ntheory as n;
use num_bigint::BigInt;
use pyo3::prelude::*;

use crate::pyint::{Int, Ints};

#[pyfunction]
fn comb_stirling(n: u64, k: u64, first_kind: bool) -> PyResult<Ints<BigInt>> {
    if let Some(count) = cc::stirling(n, k, first_kind) {
        return Ok(Ints(count));
    }
    bela_core::recursion::go_on().map_err(crate::err)?;
    Err(crate::err(bela_core::Error::Memory))
}

#[pyfunction]
fn comb_nt(n: i64, k: i64) -> Ints<BigInt> {
    Ints(cc::partitions_into(n, k))
}

#[pyfunction]
#[pyo3(signature = (n, k=None, replacement=false))]
fn comb_np_distinct(n: Int, k: Option<i64>, replacement: bool) -> Ints<Option<BigInt>> {
    Ints(cc::permutations_of_distinct(&n, k, replacement))
}

#[pyfunction]
#[pyo3(signature = (mults, k=None, replacement=false))]
fn comb_np_multiset(mults: Vec<u64>, k: Option<i64>, replacement: bool) -> Ints<Option<BigInt>> {
    Ints(cc::permutations_of_multiset(&mults, k, replacement))
}

#[pyfunction]
fn comb_aop_product(ns: Vec<u64>) -> Ints<Vec<BigInt>> {
    Ints(cc::aop_product(&ns))
}

#[pyfunction]
#[pyo3(signature = (mults, k=None))]
fn comb_multiset_partitions(mults: Vec<u64>, k: Option<u64>) -> Ints<BigInt> {
    Ints(cc::multiset_partitions(&mults, k))
}

#[pyfunction]
fn comb_subfactorial(n: u64) -> Ints<BigInt> {
    Ints(cc::subfactorial(n))
}

#[pyfunction]
fn comb_bell(n: u64) -> Ints<BigInt> {
    Ints(cc::bell(n))
}

#[pyfunction]
fn comb_partition(n: u64) -> Ints<BigInt> {
    Ints(cc::partition(n))
}

#[pyfunction]
fn nt_kronecker(a: Int, x: Int) -> i32 {
    n::kronecker_symbol(&a, &x)
}

#[pyfunction]
fn nt_udivisor_sigma(x: Int, k: u32) -> Ints<BigInt> {
    Ints(n::udivisor_sigma(&x, k))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(comb_stirling, m)?)?;
    m.add_function(wrap_pyfunction!(comb_nt, m)?)?;
    m.add_function(wrap_pyfunction!(comb_aop_product, m)?)?;
    m.add_function(wrap_pyfunction!(comb_np_distinct, m)?)?;
    m.add_function(wrap_pyfunction!(comb_np_multiset, m)?)?;
    m.add_function(wrap_pyfunction!(comb_multiset_partitions, m)?)?;
    m.add_function(wrap_pyfunction!(comb_subfactorial, m)?)?;
    m.add_function(wrap_pyfunction!(comb_bell, m)?)?;
    m.add_function(wrap_pyfunction!(comb_partition, m)?)?;
    m.add_function(wrap_pyfunction!(nt_kronecker, m)?)?;
    m.add_function(wrap_pyfunction!(nt_udivisor_sigma, m)?)?;
    Ok(())
}
