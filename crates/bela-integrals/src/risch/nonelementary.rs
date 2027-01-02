//! `NonElementaryIntegral`: an `Integral` the Risch algorithm proved to
//! have no elementary antiderivative. It is the node
//! `Compound::NonElementaryIntegral`, which behaves as an `Integral`
//! everywhere (its `doit`, printing, comparisons, ...). A changed one is an
//! `Integral` again (`bela_core`'s `integration::claim`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Context, Expr};

/// `NonElementaryIntegral(f, x)`.
pub fn non_elementary_integral(c: &Context, f: &Expr, x: &Expr) -> Result<Expr> {
    c.non_elementary_integral(f, vec![c.tuple_(vec![x.clone()])])
}

/// `NonElementaryIntegral(f, *limits)` with the limits of an integral.
pub fn non_elementary_with_limits(c: &Context, f: &Expr, limits: &[Expr]) -> Result<Expr> {
    c.non_elementary_integral(f, limits.to_vec())
}
