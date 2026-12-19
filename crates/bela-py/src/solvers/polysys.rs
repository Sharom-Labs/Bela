//! Bindings for `bela_solvers::polysys`, used by
//! `python/sympy_bela/solvers/polysys.py`.

use pyo3::prelude::*;

/// `_factor_sets(eqs)` (`_factor_sets_slow` with `slow`) for the
/// equations as lists of factor indices.
#[pyfunction]
fn _factor_sets(eqs: Vec<Vec<usize>>, slow: bool) -> Vec<Vec<usize>> {
    let r = if slow {
        bela_solvers::polysys::factor_sets_slow(&eqs)
    } else {
        bela_solvers::polysys::factor_sets(&eqs)
    };
    r.into_iter().map(|s| s.into_iter().collect()).collect()
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_factor_sets, m)?)?;
    Ok(())
}
