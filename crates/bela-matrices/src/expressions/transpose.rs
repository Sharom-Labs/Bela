//! `Transpose` and `Adjoint` (`transpose.py`, `adjoint.py`).

use super::{MatClass, raw};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `Transpose(arg)`, unevaluated.
pub fn transpose(ctx: &Context, arg: &Expr) -> Expr {
    raw(ctx, MatClass::Transpose, vec![arg.clone()])
}

/// `Adjoint(arg)`, unevaluated.
pub fn adjoint(ctx: &Context, arg: &Expr) -> Expr {
    raw(ctx, MatClass::Adjoint, vec![arg.clone()])
}

/// `Transpose.doit()` of a transpose whose argument is done:
/// `arg._eval_transpose()`, or the transpose itself.
pub fn transpose_doit(e: &Expr) -> Result<Expr> {
    let arg = &e.args()[0];
    Ok(super::doit::eval_transpose(arg)?.unwrap_or_else(|| transpose(&e.context(), arg)))
}

/// `Adjoint.doit()`: `adjoint(arg)`.
pub fn adjoint_doit(e: &Expr) -> Result<Expr> {
    super::doit::adjoint(&e.args()[0])
}
