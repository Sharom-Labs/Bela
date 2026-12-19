//! `Poly.galois_group` and the functions of
//! `sympy.polys.numberfields.galoisgroups` over
//! `bela_polytools::numberfields::galois`.
use bela_polytools::prelude::NumberfieldsGaloisContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::{PyPoly, ctx, err, pp, require};

/// `Poly.galois_group(by_name, max_tries, randomize)`: `(degree, name,
/// alt)`.
#[pyfunction]
fn _poly_galois_group(
    py: Python<'_>,
    f: &PyPoly,
    max_tries: usize,
    randomize: bool,
) -> PyResult<(usize, &'static str, bool)> {
    let f = f.inner.clone();
    py.detach(|| ctx().poly_galois_group(&f, max_tries, randomize))
        .map_err(err)
}

/// `_galois_group_degree_<n>_<method>(T, max_tries, randomize)`: the
/// group's name and `alt`, for a monic polynomial over `ZZ`.
#[pyfunction]
fn _galois_group_degree(
    py: Python<'_>,
    method: &str,
    f: &PyPoly,
    max_tries: usize,
    randomize: bool,
) -> PyResult<(&'static str, bool)> {
    let c = ctx();
    let f = f.inner.clone();
    let x = f
        .gens
        .first()
        .cloned()
        .ok_or_else(|| PyValueError::new_err("a constant polynomial"))?;
    let t = c.galois_dup(&f).map_err(err)?;
    py.detach(|| match method {
        "4_root_approx" => c.galois_group_degree_4_root_approx(&t, &x, max_tries, randomize),
        "5_hybrid" => c.galois_group_degree_5_hybrid(&t, &x, max_tries, randomize),
        _ => Err(bela_core::Error::InvalidArgument(format!(
            "no method {method}"
        ))),
    })
    .map_err(err)
}

/// `tschirnhausen_transformation(T, max_coeff, max_tries, fixed_order)`:
/// `(A, U)`, `U` in the new variable `x`.
#[pyfunction]
fn _poly_tschirnhausen(
    py: Python<'_>,
    f: &PyPoly,
    max_coeff: i64,
    max_tries: usize,
    fixed_order: bool,
    x: &Bound<'_, PyAny>,
) -> PyResult<(PyPoly, PyPoly)> {
    let x = require(x)?;
    let f = f.inner.clone();
    let (a, u) = py
        .detach(|| ctx().poly_tschirnhausen(&f, max_coeff, max_tries, fixed_order, &x))
        .map_err(err)?;

    Ok((pp(a), pp(u)))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_poly_galois_group, m)?)?;
    m.add_function(wrap_pyfunction!(_galois_group_degree, m)?)?;
    m.add_function(wrap_pyfunction!(_poly_tschirnhausen, m)?)?;
    Ok(())
}
