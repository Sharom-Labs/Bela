//! Bindings for `sympy.polys.matrices`: the methods of the `DDM`, `SDM` and
//! `DomainMatrix` shells, `DomainScalar`, and the modules' functions. The
//! algorithms are `bela_polys::matrices`.

pub(crate) mod bind;
mod ddm;
mod dense;
mod dm;
mod eigen;
mod normalforms;
pub(crate) mod rep;
pub(crate) mod scalar;
mod sdm;

use pyo3::prelude::*;

use crate::submodule::add;

pub fn register(pkg: &Bound<'_, PyModule>) -> PyResult<()> {
    let m = add(pkg, "polys.matrices", |m| {
        m.add_function(wrap_pyfunction!(rep::_register_matrix_classes, m)?)?;
        m.add_class::<bind::NativeMethod>()
    })?;
    add(&m, "polys.matrices.ddm", ddm::register)?;
    add(&m, "polys.matrices.sdm", sdm::register)?;
    add(&m, "polys.matrices.domainmatrix", dm::register)?;
    add(&m, "polys.matrices.dense", dense::register)?;
    add(
        &m,
        "polys.matrices.normalforms",
        normalforms::register_normalforms,
    )?;
    add(&m, "polys.matrices.lll", normalforms::register_lll)?;
    add(&m, "polys.matrices.eigen", eigen::register)?;
    add(&m, "polys.matrices.domainscalar", |m| {
        m.add_class::<scalar::DomainScalar>()
    })?;
    Ok(())
}
