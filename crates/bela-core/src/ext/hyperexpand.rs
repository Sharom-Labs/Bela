//! Lazy hypergeometric expansion supplied by `bela-simplify`.
//! Rewrite options and the nonrep memo setting are kernel data; formula
//! collections, shift operators and Meijer expansion belong above the kernel.

use std::sync::OnceLock;

use crate::{Context, Expr, Result};

/// The `rewrite` argument of `_hyperexpand` and `_meijergexpand`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rewrite {
    /// No rewrite (`rewrite=None`).
    Off,
    /// `'nonrepsmall'` for hypergeometric functions, none for G functions.
    Default,
    /// `'nonrep'`.
    NonRep,
    /// `'nonrepsmall'`.
    NonRepSmall,
}

const NONREP: crate::build::memo::Field<bool> = crate::build::memo::field!(nonrep);

/// Restores the 'nonrep' setting when dropped.
pub struct NonrepGuard(bool);

impl Drop for NonrepGuard {
    fn drop(&mut self) {
        NONREP.set(self.0);
    }
}

/// Rewrite HyperRep functions 'nonrep' (`on`) until the guard drops.
pub fn nonrep_guard(on: bool) -> NonrepGuard {
    NonrepGuard(NONREP.replace(on))
}

/// Read the memo-keyed setting shared with the integration subsystem.
pub fn nonrep() -> bool {
    NONREP.get()
}

type ExpandHyper = fn(&Context, &[Expr], &[Expr], &Expr, Rewrite) -> Result<Expr>;
type ExpandMeijer = fn(&Context, &Expr, bool, Rewrite, Option<&Expr>) -> Result<Option<Expr>>;

/// Exact entry points used by kernel traversal and upper consumers. A single
/// registration publishes all three together, preserving their distinct
/// held-function/error contracts.
pub struct Hyperexpand {
    pub hyper: fn(&Context, &[Expr], &[Expr], &Expr) -> Result<Expr>,
    pub hyper_full: ExpandHyper,
    pub meijer: ExpandMeijer,
}

static HYPEREXPAND: OnceLock<Hyperexpand> = OnceLock::new();

/// Install the implementation (first registration wins).
pub fn register(implementation: Hyperexpand) {
    let _ = HYPEREXPAND.set(implementation);
}

fn implementation() -> Result<&'static Hyperexpand> {
    HYPEREXPAND.get().ok_or_else(|| {
        crate::ext::required::missing(
            "bela-simplify",
            "hyperexpand: the simplification subsystem is not installed",
        )
    })
}

pub fn hyper(c: &Context, ap: &[Expr], bq: &[Expr], z: &Expr) -> Result<Expr> {
    (implementation()?.hyper)(c, ap, bq, z)
}

pub fn hyper_full(
    c: &Context,
    ap: &[Expr],
    bq: &[Expr],
    z: &Expr,
    rewrite: Rewrite,
) -> Result<Expr> {
    (implementation()?.hyper_full)(c, ap, bq, z, rewrite)
}

pub fn meijer(
    c: &Context,
    e: &Expr,
    allow_hyper: bool,
    rewrite: Rewrite,
    place: Option<&Expr>,
) -> Result<Option<Expr>> {
    (implementation()?.meijer)(c, e, allow_hyper, rewrite, place)
}
