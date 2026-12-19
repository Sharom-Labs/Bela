//! `sympy.holonomic` in the engine: differential and recurrence operator
//! algebras over `K[x]`, holonomic functions and their arithmetic
//! (addition, multiplication, powers, derivatives, composition), and the
//! conversions from expressions (`expr_to_holonomic`, `from_hyper`,
//! `from_meijerg`).
//!
//! The one step that needs SymPy machinery the engine does not have yet
//! (the series expansions behind `change_ics`) goes through a [`Host`];
//! the Python bindings install one that calls back into Python.
#![allow(non_snake_case)]

pub mod api;
pub mod convert;
mod error;
pub mod function;
pub mod local;
pub mod nullspace;
pub mod operator;
pub mod poly;
pub mod util;

use std::sync::OnceLock;

pub use error::{Error, Result};
pub use function::{Hf, Ics, Val};
pub use operator::{Alg, Op};
pub use poly::{Base, Dup, Frac};
use bela_core::{Context, Expr};

/// Operations of SymPy the holonomic algorithms need but the engine does
/// not provide natively.
pub trait Host: Send + Sync {
    /// `f.change_ics(b, lenics)`: the function with initial conditions at
    /// `b` (from its series expansion there).
    fn change_ics(&self, f: &Hf, b: &Expr, lenics: Option<usize>) -> Result<Hf>;

    /// `z.atoms(Symbol).pop()` when `z` has several symbols: Python's set
    /// order (`None`: the first in sorted order).
    fn pop_symbol(&self, _z: &Expr) -> Result<Option<Expr>> {
        Ok(None)
    }
}

static HOST: OnceLock<Box<dyn Host>> = OnceLock::new();

/// Install the host (once per process; later calls are ignored).
pub fn set_host(h: Box<dyn Host>) {
    let _ = HOST.set(h);
}

/// The installed host, or an error naming the operation.
pub(crate) fn host(what: &str) -> Result<&'static dyn Host> {
    HOST.get()
        .map(|h| h.as_ref())
        .ok_or_else(|| Error::Unsupported(format!("{what} needs a host")))
}

/// The global context the algorithms build expressions in.
pub(crate) fn ctx() -> &'static Context {
    Context::global()
}

pub mod numerical;
pub mod sequence;
pub mod series;
