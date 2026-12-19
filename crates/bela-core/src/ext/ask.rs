//! The new-style assumption queries kernel code makes: SymPy's core and
//! sets import `sympy.assumptions` lazily for `is_eq(lhs, rhs,
//! assumptions)` and `ask(Q.p(x))`. The assumptions subsystem
//! (`crate::assumptions` until its peel) registers the implementation;
//! an absent provider is a named internal configuration error, not an
//! assumption-free answer.

use std::sync::OnceLock;

use crate::error::Result;
use crate::expr::{Context, Expr};

/// The queries the assumptions subsystem answers for the kernel.
pub trait Ask: Send + Sync + 'static {
    /// `ask(proposition, assumptions)` with the context assumptions
    /// `context` and the global assumptions `global`.
    fn ask(
        &self,
        c: &Context,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>>;

    /// `is_eq(lhs, rhs, assumptions)` (`sympy/core/relational.py`).
    fn is_eq(
        &self,
        c: &Context,
        lhs: &Expr,
        rhs: &Expr,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<Option<bool>>;
}

static ASK: OnceLock<&'static dyn Ask> = OnceLock::new();

/// Register the assumptions subsystem (the first registration wins).
pub fn register(a: &'static dyn Ask) {
    let _ = ASK.set(a);
}

/// `ask(proposition, assumptions)`; undecided when no assumptions
/// subsystem is installed.
pub fn ask(
    c: &Context,
    proposition: &Expr,
    assumptions: &Expr,
    context: &[Expr],
    global: &[Expr],
) -> Result<Option<bool>> {
    match ASK.get() {
        Some(a) => a.ask(c, proposition, assumptions, context, global),
        None => Err(super::required::missing("bela-assumptions", "ask")),
    }
}

/// `is_eq(lhs, rhs, assumptions)`; without an assumptions subsystem,
/// `is_eq(lhs, rhs)` alone.
pub fn is_eq(
    c: &Context,
    lhs: &Expr,
    rhs: &Expr,
    assumptions: Option<&Expr>,
    global: &[Expr],
) -> Result<Option<bool>> {
    match ASK.get() {
        Some(a) => a.is_eq(c, lhs, rhs, assumptions, global),
        None => Err(super::required::missing("bela-assumptions", "is_eq")),
    }
}
