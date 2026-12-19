//! The binding parts of `sympy.polys.polytools` not yet in the shared
//! table: the constructors' option handling, Galois groups and the
//! rational-coefficient helpers. (The polytools functions and `Poly`'s
//! methods are table operations: `bela_native`.)

pub(crate) mod constructor;
mod galois;
mod roots;

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::polys::groebner::register_basis(m)?;
    constructor::register(m)?;
    roots::register(m)?;
    galois::register(m)?;
    crate::native::add_functions(m, &["gff"])?;
    Ok(())
}
