//! `SDM`'s algorithms: echelon forms, determinants, inverses, factorizations, nullspaces, characteristic polynomials, the shape tests and LLL; and the module's `sdm_irref`, `sdm_rref_den`.

use super::*;

// `sdm_irref(A)`: `(rref dict, pivots, nonzero_columns)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__polys__matrices__sdm__sdm_irref!()]
#[allow(non_snake_case)]
#[pyfunction]
pub fn sdm_irref<'py>(
    A: &Obj<'py>,
) -> PyResult<(Bound<'py, PyDict>, Vec<usize>, Bound<'py, PyDict>)> {
    let py = A.py();
    let m = read_sdm(A)?;
    let (r, pivots, nzc) = sparse::irref(&m.a, &m.dom).map_err(dm_err)?;
    let nz = PyDict::new(py);
    for (c, s) in nzc {
        nz.set_item(c, pyo3::types::PySet::new(py, s)?)?;
    }
    Ok((dod_dict(py, &r, &m.dom)?, pivots, nz))
}

// `sdm_rref_den(A, K)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__polys__matrices__sdm__sdm_rref_den!()]
#[allow(non_snake_case)]
#[pyfunction]
pub fn sdm_rref_den<'py>(
    A: &Obj<'py>,
    K: &Obj<'py>,
) -> PyResult<(Bound<'py, PyDict>, Obj<'py>, Vec<usize>)> {
    let py = A.py();
    let dom = dom_of(K)?;
    let rows = read_dod(A.cast::<PyDict>()?, &dom)?;
    let (r, den, pivots) = sparse::rref_den(&rows, &dom).map_err(dm_err)?;
    Ok((dod_dict(py, &r, &dom)?, to_py(py, &den, &dom)?, pivots))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    macro_rules! add {
        ($($f:ident),* $(,)?) => { $( m.add_function(wrap_pyfunction!($f, m)?)?; )* };
    }
    add!(sdm_irref, sdm_rref_den);
    Ok(())
}
