//! `convert_matrix_to_array` (`from_matrix_to_array.py`): a matrix
//! expression as an array expression (products as contractions, sums as
//! `ArrayAdd`, transposes as `PermuteDims`, ...).
#[allow(unused_imports)]
use crate::prelude::*;

use super::shape::{get_shape, rank};
use super::{add, contraction, diagonal, elements, is_matrix_expr, permute, product};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use bela_matrices::MatClass as M;
use bela_matrices::expressions as mx;

/// `convert_matrix_to_array(expr)`.
pub fn convert_matrix_to_array(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let conv = |x: &Expr| convert_matrix_to_array(x);
    match mx::class(e) {
        Some(M::MatMul) => {
            let mut nonmat = vec![];
            let mut mats = vec![];
            for a in e.args() {
                if is_matrix_expr(a) {
                    mats.push(a.clone());
                } else {
                    nonmat.push(conv(a)?);
                }
            }
            let groups: Vec<Vec<usize>> = (0..mats.len().saturating_sub(1))
                .map(|i| vec![2 * i + 1, 2 * i + 2])
                .collect();
            let scalar = if nonmat.is_empty() {
                ctx.one()
            } else {
                product::tensor_product(&ctx, nonmat)?
            };
            let mut factors = vec![];
            if !scalar.is_one() {
                factors.push(scalar);
            }
            for m in &mats {
                factors.push(conv(m)?);
            }
            let tp = product::tensor_product(&ctx, factors)?;
            contraction::contraction(&ctx, &tp, groups)
        }
        Some(M::MatAdd) => {
            let args = e.args().iter().map(conv).collect::<Result<Vec<_>>>()?;
            add::array_add(&ctx, args)
        }
        Some(M::Transpose) => permute::permute_dims(&ctx, &conv(&e.args()[0])?, &[1, 0]),
        Some(M::Trace) => {
            let inner = conv(&e.args()[0])?;
            let n = super::shape::shape_of(&inner)?.map_or(0, |s| s.len());
            contraction::contraction(&ctx, &inner, vec![vec![0, n.saturating_sub(1)]])
        }
        Some(M::MatPow | M::Inverse) => {
            let exp = &e.args()[1];
            if !matches!(exp.as_number(), Some(crate::Number::Integer(_))) {
                // A matrix function is not an entrywise scalar function.
                // Only a 1x1 matrix has the scalar-power interpretation.
                let (rows, cols) = mx::shape(e)?;
                if rows.is_one() && cols.is_one() {
                    let base = conv(&e.args()[0])?;
                    let b = ctx.dummy(Some("b"), &[], None)?;
                    let f = ctx.lambda1(&b, &ctx.pow(&b, exp)?)?;
                    return elements::apply_func(&ctx, &f, &base);
                }
                return Ok(e.clone());
            }
            match mx::as_int(exp) {
                Some(n) if n > 0 => {
                    // Multiply matrix bases BEFORE converting: converted
                    // transposes/diagonals are arrays, not MatMul operands.
                    let m = mx::matmul::new(&ctx, vec![e.args()[0].clone(); n as usize], true)?;
                    conv(&m)
                }
                _ => Ok(e.clone()),
            }
        }
        Some(M::HadamardProduct) => {
            let args = e.args().iter().map(conv).collect::<Result<Vec<_>>>()?;
            let n = args.len();
            let tp = product::tensor_product(&ctx, args)?;
            let groups = vec![
                (0..n).map(|i| 2 * i).collect(),
                (0..n).map(|i| 2 * i + 1).collect(),
            ];
            diagonal::diagonal(&ctx, &tp, groups, false)
        }
        Some(M::HadamardPower) => {
            let (base, exp) = (&e.args()[0], &e.args()[1]);
            match mx::as_int(exp) {
                Some(n) if n > 0 => {
                    let h =
                        mx::hadamard::product(&ctx, vec![base.clone(); n as usize], false, true)?;
                    conv(&h)
                }
                _ => {
                    let d = ctx.dummy(Some("d"), &[], None)?;
                    let f = ctx.lambda1(&d, &ctx.pow(&d, exp)?)?;
                    elements::apply_func(&ctx, &f, base)
                }
            }
        }
        Some(M::KroneckerProduct) => {
            let args = e.args().iter().map(conv).collect::<Result<Vec<_>>>()?;
            let n = args.len();
            let mut p: Vec<usize> = (0..n).map(|i| 2 * i).collect();
            p.extend((0..n).map(|i| 2 * i + 1));
            let tp = product::tensor_product(&ctx, args)?;
            let pd = permute::permute_dims(&ctx, &tp, &p)?;
            let (r, c) = mx::shape(e)?;
            elements::reshape(&ctx, &pd, vec![r, c])
        }
        _ => match e.node() {
            Node::Add(_) => {
                let args = crate::order::sympy_args(e)
                    .iter()
                    .map(conv)
                    .collect::<Result<Vec<_>>>()?;
                add::array_add(&ctx, args)
            }
            Node::Mul(_) => {
                let a = crate::order::sympy_args(e);
                let args = a.iter().map(conv).collect::<Result<Vec<_>>>()?;
                product::tensor_product(&ctx, args)
            }
            Node::Pow([b, x]) => {
                let base = conv(b)?;
                if get_shape(&base)?.is_some_and(|shape| shape.is_empty()) {
                    if super::coefficients::plain_scalar(&base)? {
                        return ctx.pow(&base, x);
                    }
                    if let Some(n) = mx::as_int(x).filter(|&n| n > 0) {
                        return product::tensor_product(&ctx, vec![base; n as usize]);
                    }
                    // A lambda capturing a shaped exponent would hide that
                    // exponent's derivative from the array chain rule. Keep
                    // such scalar powers explicit (a rejected master error).
                    if ctx
                        .free_symbols(x)
                        .iter()
                        .any(|s| mx::is_matrix(s) || super::is_array_expr(s))
                    {
                        return Ok(e.clone());
                    }
                    let d = ctx.dummy(Some("d"), &[], None)?;
                    let function = ctx.lambda1(&d, &ctx.pow(&d, x)?)?;
                    return elements::apply_func(&ctx, &function, &base);
                }
                if super::rel_true(Compound::StrictGreaterThan, x, &ctx.zero()) {
                    let n = mx::as_int(x).ok_or_else(|| {
                        Error::Type(format!(
                            "'{}' object cannot be interpreted as an integer",
                            crate::order::class_name(x)
                        ))
                    })?;
                    return product::tensor_product(&ctx, vec![base; n as usize]);
                }
                Ok(e.clone())
            }
            _ => Ok(e.clone()),
        },
    }
}

/// The rank of the converted expression (for the derivative's checks).
pub fn converted_rank(e: &Expr) -> Result<usize> {
    rank(e)
}

/// The shape of the converted expression.
pub fn converted_shape(e: &Expr) -> Result<Vec<Expr>> {
    Ok(get_shape(e)?.unwrap_or_default())
}
