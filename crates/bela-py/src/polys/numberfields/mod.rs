//! Bindings for `sympy.polys.numberfields`: `AlgebraicNumber`'s methods,
//! primitive elements and field isomorphisms (`bela_polytools::numberfields`),
//! and orders, ideals and prime decomposition (`bela_polys::numberfields`).

pub(crate) mod algnum;
pub(crate) mod basis;
pub(crate) mod primes;
pub(crate) mod subfield;
pub(crate) mod utilities;

use pyo3::prelude::*;

use crate::submodule::add;

pub fn register(pkg: &Bound<'_, PyModule>) -> PyResult<()> {
    let m = add(pkg, "polys.numberfields", |_| Ok(()))?;
    add(&m, "polys.numberfields.algebraicnumber", algnum::register)?;
    add(&m, "polys.numberfields.subfield", subfield::register)?;
    add(&m, "polys.numberfields.modules", |_| Ok(()))?;
    add(&m, "polys.numberfields.basis", basis::register)?;
    add(&m, "polys.numberfields.primes", primes::register)?;
    add(&m, "polys.numberfields.utilities", utilities::register)?;
    Ok(())
}
