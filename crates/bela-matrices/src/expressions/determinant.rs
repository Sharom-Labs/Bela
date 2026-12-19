//! `Determinant` and `Permanent` (`determinant.py`).

use super::{MatClass, is_matrix, is_square, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `Determinant(mat)`, unevaluated.
pub fn new(ctx: &Context, mat: &Expr) -> Result<Expr> {
    if !is_matrix(mat) {
        return Err(Error::Type(format!(
            "Input to Determinant, {mat}, not a matrix"
        )));
    }
    if is_square(mat)? == Some(false) {
        return Err(Error::NonSquare("Det of a non-square matrix".into()));
    }
    Ok(raw(ctx, MatClass::Determinant, vec![mat.clone()]))
}

/// `det(mat)`: `Determinant(mat).doit()`.
pub fn det(mat: &Expr) -> Result<Expr> {
    doit(&new(&mat.context(), mat)?, true)
}

/// `Determinant.doit(deep)`: the argument's `_eval_determinant`, or the
/// determinant itself.
pub fn doit(e: &Expr, deep: bool) -> Result<Expr> {
    let mut arg = e.args()[0].clone();
    if deep {
        arg = super::doit::doit(&arg, true)?;
    }
    Ok(super::doit::eval_determinant(&arg)?.unwrap_or_else(|| e.clone()))
}

/// `Permanent(mat)`, unevaluated.
pub fn permanent(ctx: &Context, mat: &Expr) -> Result<Expr> {
    if !is_matrix(mat) {
        return Err(Error::Type(format!(
            "Input to Permanent, {mat}, not a matrix"
        )));
    }
    Ok(raw(ctx, MatClass::Permanent, vec![mat.clone()]))
}
