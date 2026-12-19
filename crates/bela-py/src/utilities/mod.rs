//! `sympy.utilities`: the combinatorial generators and sequence helpers of
//! `iterables` and the multiset partition machinery of `enumerative`, over
//! the algorithms of `bela_combinatorics::iterables`. The extension
//! modules `sympy_bela._sympy_bela.utilities.iterables` and
//! `sympy_bela._sympy_bela.utilities.enumerative`.

mod iterables;

use pyo3::prelude::*;

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let pkg = crate::submodule::add(m, "utilities", |_p| Ok(()))?;
    crate::submodule::add(&pkg, "utilities.iterables", iterables::register)?;
    crate::submodule::add(&pkg, "utilities.enumerative", |_| Ok(()))?;
    Ok(())
}
