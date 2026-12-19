//! `sympy.polys.groebnertools` and `fglmtools`: Groebner bases of
//! `PolyElement`s, computed by `bela_polys::groebnertools`.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use bela_polys::groebnertools as gt;

use super::conv::*;
use crate::polys::conv::coef_out;
use crate::polys::errors::perr;

/// `_buchberger(f, ring)`.
#[pyfunction]
fn _buchberger<'py>(f: &Obj<'py>, ring: &Obj<'py>) -> PyResult<Obj<'py>> {
    let r = ring_in(ring)?;
    polys_out(
        ring.py(),
        gt::buchberger(&polys_in(f, Some(&r))?, &r).map_err(perr)?,
    )
}

/// `_f5b(F, ring)`.
#[pyfunction]
fn _f5b<'py>(f: &Obj<'py>, ring: &Obj<'py>) -> PyResult<Obj<'py>> {
    let r = ring_in(ring)?;
    polys_out(
        ring.py(),
        gt::f5b(&polys_in(f, Some(&r))?, &r).map_err(perr)?,
    )
}

// -- fglmtools ----------------------------------------------------------------

/// `_representing_matrices(basis, G, ring)`.
#[pyfunction]
#[allow(non_snake_case)]
fn _representing_matrices<'py>(
    basis: Vec<Vec<usize>>,
    G: &Obj<'py>,
    ring: &Obj<'py>,
) -> PyResult<Obj<'py>> {
    let py = ring.py();
    let r = ring_in(ring)?;
    let ms = gt::representing_matrices(&basis, &polys_in(G, Some(&r))?, &r).map_err(perr)?;
    let out = ms
        .iter()
        .map(|m| {
            m.iter()
                .map(|row| {
                    row.iter()
                        .map(|c| coef_out(py, c, &r.dom))
                        .collect::<PyResult<Vec<_>>>()
                })
                .collect::<PyResult<Vec<_>>>()
        })
        .collect::<PyResult<Vec<_>>>()?;
    out.into_bound_py_any(py)
}

pub fn register_groebnertools(m: &Bound<'_, PyModule>) -> PyResult<()> {
    for f in [
        wrap_pyfunction!(_buchberger, m)?,
        wrap_pyfunction!(_f5b, m)?,
    ] {
        m.add_function(f)?;
    }
    Ok(())
}

pub fn register_fglmtools(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["matrix_fglm"])?;
    m.add_function(wrap_pyfunction!(_representing_matrices, m)?)?;
    Ok(())
}
