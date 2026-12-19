//! `sympy.polys.modulargcd` over `bela_polys::modulargcd`: modular gcds
//! of `PolyElement`s over `ZZ` and over algebraic fields.

use num_bigint::BigInt;
use pyo3::prelude::*;
use bela_polys::modulargcd as mg;
use bela_polys::rings::SPoly;

use crate::polys::errors::perr;
use crate::polys::groebner::{poly_in, poly_out, ring_in};

type Obj<'py> = Bound<'py, PyAny>;

fn pair(f: &Obj<'_>, g: &Obj<'_>) -> PyResult<(SPoly, SPoly)> {
    let fp = poly_in(f, None)?;
    let gp = poly_in(g, Some(&fp.ring))?;
    Ok((fp, gp))
}

/// `_chinese_remainder_reconstruction_multivariate(hp, hq, p, q)`.
#[pyfunction]
fn _chinese_remainder_reconstruction_multivariate<'py>(
    hp: &Obj<'py>,
    hq: &Obj<'py>,
    p: BigInt,
    q: BigInt,
) -> PyResult<Obj<'py>> {
    let py = hp.py();
    let (hp, hq) = pair(hp, hq)?;
    poly_out(py, mg::crt_multivariate(&hp, &hq, &p, &q).map_err(perr)?)
}

/// `_to_ZZ_poly(f, ring)`.
#[pyfunction]
#[pyo3(name = "_to_ZZ_poly")]
fn to_zz_poly<'py>(f: &Obj<'py>, ring: &Obj<'py>) -> PyResult<Obj<'py>> {
    let r = ring_in(ring)?;
    let f = poly_in(f, None)?;
    poly_out(ring.py(), mg::to_zz_poly(&f, &r).map_err(perr)?)
}

/// `_to_ANP_poly(f, ring)`.
#[pyfunction]
#[pyo3(name = "_to_ANP_poly")]
fn to_anp_poly<'py>(f: &Obj<'py>, ring: &Obj<'py>) -> PyResult<Obj<'py>> {
    let r = ring_in(ring)?;
    let f = poly_in(f, None)?;
    poly_out(ring.py(), mg::to_anp_poly(&f, &r).map_err(perr)?)
}

/// `_func_field_modgcd_m(f, g, minpoly)`.
#[pyfunction]
fn _func_field_modgcd_m<'py>(f: &Obj<'py>, g: &Obj<'py>, minpoly: &Obj<'py>) -> PyResult<Obj<'py>> {
    let py = f.py();
    let (f, g) = pair(f, g)?;
    let m = poly_in(minpoly, None)?;
    let h = py
        .detach(|| mg::func_field_modgcd_m(&f, &g, &m))
        .map_err(perr)?;
    poly_out(py, h)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "modgcd_univariate",
            "modgcd_bivariate",
            "modgcd_multivariate",
            "func_field_modgcd",
        ],
    )?;
    m.add_function(wrap_pyfunction!(
        _chinese_remainder_reconstruction_multivariate,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(to_zz_poly, m)?)?;
    m.add_function(wrap_pyfunction!(to_anp_poly, m)?)?;
    m.add_function(wrap_pyfunction!(_func_field_modgcd_m, m)?)?;
    Ok(())
}
