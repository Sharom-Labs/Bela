//! `FunctionMatrix(rows, cols, lamda)` (`funcmatrix.py`): the entries are
//! `lamda(i, j)`.

use super::shape::check_dim;
use super::{MatClass, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `FunctionMatrix(rows, cols, lamda)` with `lamda` a `Lambda` of two
/// variables (the bindings turn a function class into one).
pub fn new(ctx: &Context, rows: &Expr, cols: &Expr, lamda: &Expr) -> Result<Expr> {
    check_dim(rows)?;
    check_dim(cols)?;
    if lambda_parts(lamda).is_none_or(|(sig, _)| sig.len() != 2) {
        return Err(Error::InvalidArgument(format!(
            "{lamda} should be able to accept 2 arguments."
        )));
    }
    Ok(raw(
        ctx,
        MatClass::FunctionMatrix,
        vec![rows.clone(), cols.clone(), lamda.clone()],
    ))
}

/// The signature and body of a `Lambda`.
fn lambda_parts(e: &Expr) -> Option<(Vec<Expr>, Expr)> {
    if !crate::lambda::is_lambda(e) {
        return None;
    }
    let (sig, body) = e.context().lambda_parts(e).ok()?;
    Some((sig.args().to_vec(), body))
}

/// `lamda(i, j)`.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let lamda = &e.args()[2];
    let (sig, body) =
        lambda_parts(lamda).ok_or_else(|| Error::Type(format!("{lamda} is not a Lambda")))?;
    let pairs = [(sig[0].clone(), i.clone()), (sig[1].clone(), j.clone())];
    e.context().replace_free(&body, &pairs)
}

/// `doit`: unchanged.
pub fn doit(e: &Expr) -> Result<Expr> {
    Ok(e.clone())
}

/// `_eval_transpose`: the default.
pub fn eval_transpose(_e: &Expr) -> Result<Option<Expr>> {
    Ok(None)
}
