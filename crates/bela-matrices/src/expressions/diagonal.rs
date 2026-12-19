//! `DiagonalMatrix`, `DiagonalOf` and `DiagMatrix` (`diagonal.py`).

use super::{MatClass, as_int, is, is_explicit, is_matrix, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::matrix_node as immutable;

/// `diagonal_length` of a `(r, c)` shape: `min(r, c)` where known.
fn diagonal_length(ctx: &Context, r: &Expr, c: &Expr) -> Option<Expr> {
    match (as_int(r), as_int(c)) {
        (Some(a), Some(b)) => Some(ctx.int(a.min(b))),
        (Some(_), None) => Some(r.clone()),
        (None, Some(_)) => Some(c.clone()),
        _ if r == c => Some(r.clone()),
        // Python's `min(r, c)`: `c < r` must have a truth value.
        _ => match ctx.relational(Compound::StrictLessThan, c, r).ok()?.node() {
            Node::Special(Special::True) => Some(c.clone()),
            Node::Special(Special::False) => Some(r.clone()),
            _ => None,
        },
    }
}

/// `DiagonalMatrix(A).diagonal_length` and `DiagonalOf(A).diagonal_length`.
pub fn length(e: &Expr) -> Result<Option<Expr>> {
    let (r, c) = shape(&e.args()[0])?;
    Ok(diagonal_length(&e.context(), &r, &c))
}

/// `DiagonalOf(arg).shape`: `(diagonal_length, 1)`.
pub fn diagonal_of_shape(e: &Expr) -> Result<(Expr, Expr)> {
    let ctx = e.context();
    let (r, c) = shape(&e.args()[0])?;
    let m = diagonal_length(&ctx, &r, &c)
        .ok_or_else(|| Error::Type("cannot determine the diagonal length".into()))?;
    Ok((m, ctx.one()))
}

/// `DiagMatrix(vector).shape`: square, of the vector's length.
pub fn diag_matrix_shape(e: &Expr) -> Result<(Expr, Expr)> {
    let (r, c) = shape(&e.args()[0])?;
    let dim = if r.is_one() { c } else { r };
    Ok((dim.clone(), dim))
}

/// `DiagMatrix(vector)`.
pub fn diag_matrix(ctx: &Context, vector: &Expr) -> Result<Expr> {
    if !is_matrix(vector) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'shape'",
            crate::order::class_name(vector)
        )));
    }
    Ok(raw(ctx, MatClass::DiagMatrix, vec![vector.clone()]))
}

fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

/// `_entry(i, j)`.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let arg = &e.args()[0];
    let kd = |a: &Expr, b: &Expr| ctx.kronecker_delta(a, b, None);
    match super::class(e) {
        Some(MatClass::DiagonalMatrix) => {
            let (r, c) = shape(arg)?;
            if let Some(m) = diagonal_length(&ctx, &r, &c) {
                if is_true(&ctx.relational(Compound::GreaterThan, i, &m)?)
                    || is_true(&ctx.relational(Compound::GreaterThan, j, &m)?)
                {
                    return Ok(ctx.zero());
                }
            }
            match super::shape::eq(&ctx, i, j) {
                Some(true) => super::matexpr::getitem(arg, i, i),
                Some(false) => Ok(ctx.zero()),
                None => Ok(ctx.mul_(vec![super::matexpr::getitem(arg, i, j)?, kd(i, j)?])),
            }
        }
        Some(MatClass::DiagonalOf) => super::matexpr::entry(arg, i, i),
        _ => {
            let column = !shape(arg)?.0.is_one();
            let mut result = if column {
                super::matexpr::entry(arg, i, &ctx.zero())?
            } else {
                super::matexpr::entry(arg, &ctx.zero(), j)?
            };
            if i != j {
                result = ctx.mul_(vec![result, kd(i, j)?]);
            }
            Ok(result)
        }
    }
}

/// `doit`: `DiagMatrix.doit` makes an explicit vector a diagonal matrix
/// and pulls out scalars; the others are rebuilt as they are.
pub fn doit(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    if !is(e, MatClass::DiagMatrix) {
        return Ok(e.clone());
    }
    let mut vector = e.args()[0].clone();
    let (r, c) = shape(&vector)?;
    if r.is_one() && c.is_one() || super::special::is_identity(&vector) == Some(true) {
        return Ok(vector);
    }
    if is_explicit(&vector) {
        let m = immutable::to_matrix(&vector)?;
        let n = m.rows.max(m.cols);
        let mut data = Vec::with_capacity(n * n);
        for i in 0..n {
            for j in 0..n {
                data.push(if i == j {
                    m.data[i].clone()
                } else {
                    ctx.zero()
                });
            }
        }
        return immutable::new(&ctx, n, n, data);
    }
    if is(&vector, MatClass::MatMul) {
        let (mats, scalars): (Vec<Expr>, Vec<Expr>) =
            vector.args().iter().cloned().partition(is_matrix);
        if !scalars.is_empty() {
            let prod = super::matmul::doit(&super::matmul::new(&ctx, mats, true)?)?;
            let inner = doit(&diag_matrix(&ctx, &prod)?)?;
            return super::ops::mul(&ctx.mul_(scalars), &inner);
        }
    }
    if is(&vector, MatClass::Transpose) {
        vector = vector.args()[0].clone();
    }
    diag_matrix(&ctx, &vector)
}

/// `_eval_transpose`: a `DiagMatrix` is its own transpose.
pub fn eval_transpose(e: &Expr) -> Result<Option<Expr>> {
    if is(e, MatClass::DiagMatrix) {
        return Ok(Some(e.clone()));
    }
    Ok(None)
}
