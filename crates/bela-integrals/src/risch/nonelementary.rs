//! `NonElementaryIntegral`: an `Integral` the Risch algorithm proved to
//! have no elementary antiderivative. It is the node
//! `Compound::NonElementaryIntegral`, which behaves as an `Integral`
//! everywhere (its `doit`, `subs`, printing, ...) but keeps its class.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Context, Expr};

/// `NonElementaryIntegral(f, x)`.
pub fn non_elementary_integral(c: &Context, f: &Expr, x: &Expr) -> Result<Expr> {
    c.limits_new_(
        Compound::NonElementaryIntegral,
        f,
        vec![c.tuple_(vec![x.clone()])],
        1,
    )
}

/// `NonElementaryIntegral(f, *limits)` with the limits of an integral.
pub fn non_elementary_with_limits(c: &Context, f: &Expr, limits: &[Expr]) -> Result<Expr> {
    c.limits_new_(Compound::NonElementaryIntegral, f, limits.to_vec(), 1)
}
