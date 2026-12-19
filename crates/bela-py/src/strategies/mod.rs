//! Rewrite strategies (`sympy.strategies`), one extension submodule per
//! SymPy module (`sympy_bela._sympy_bela.strategies.*`).
//!
//! A rule is any Python callable from expression to expression; a
//! strategy combines rules into a new one. The combinators, the tree
//! traversals and the generic rules run here, calling back into Python
//! only for the user's rules, keys and predicates.

use pyo3::prelude::*;

pub(crate) mod branch;
pub(crate) mod fns;
mod rl;
pub(crate) mod rule;
mod tools;
mod traverse;
mod tree;

use crate::submodule::{add, reexport};

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let pkg = add(m, "strategies", |_| Ok(()))?;
    let util = add(&pkg, "strategies.util", fns::register_util)?;
    add(&pkg, "strategies.rl", rl::register)?;
    add(&pkg, "strategies.traverse", |t| {
        traverse::register(t)?;
        t.add("basic_fns", util.getattr("basic_fns")?)
    })?;
    add(&pkg, "strategies.tree", tree::register)?;
    add(&pkg, "strategies.tools", tools::register)?;
    let br = add(&pkg, "strategies.branch", |_| Ok(()))?;
    add(&br, "strategies.branch.core", branch::register_core)?;
    add(&br, "strategies.branch.traverse", branch::register_traverse)?;
    add(&br, "strategies.branch.tools", branch::register_tools)?;
    reexport(
        &br,
        &[
            ("tools", &["canon"]),
            (
                "core",
                &[
                    "chain",
                    "condition",
                    "debug",
                    "do_one",
                    "exhaust",
                    "multiplex",
                    "notempty",
                    "onaction",
                    "sfilter",
                    "yieldify",
                ],
            ),
        ],
    )
}
