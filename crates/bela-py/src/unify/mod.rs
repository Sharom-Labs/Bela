//! Bindings for `bela-core`'s unifier, one submodule per `sympy.unify`
//! module (`sympy_bela._sympy_bela.unify.*`).
//!
//! The terms are Python objects; the search runs in Rust and calls back
//! only for Python equality, `CondVariable` predicates, user predicates
//! and the expression constructors.

use pyo3::prelude::*;

mod core;
mod rewrite;
mod terms;

use crate::submodule::{add, reexport};

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let pkg = add(m, "unify", |_| Ok(()))?;
    add(&pkg, "unify.core", core::register)?;
    add(&pkg, "unify.rewrite", rewrite::register)?;
    reexport(&pkg, &[("rewrite", &["rewriterule"])])
}
