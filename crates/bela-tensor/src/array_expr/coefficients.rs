//! Structural scalar coefficients of array expressions (master #30132).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{ArrClass as A, class, is, is_matrix_expr, product, shape::get_shape};
use crate::error::Result;
use crate::expr::{Context, Expr, Node};
use bela_matrices::expressions as mx;

fn array_node(e: &Expr) -> bool {
    class(e).is_some_and(|c| !matches!(c, A::ArrayElement | A::TensorProduct))
}

/// Ordinary scalars, not rank-zero array operations.
pub(super) fn plain_scalar(e: &Expr) -> Result<bool> {
    Ok(!array_node(e) && get_shape(e)?.is_some_and(|s| s.is_empty()))
}

/// Extract only structurally visible coefficients; preserve array operations.
pub(super) fn split(e: &Expr) -> Result<(Expr, Option<Expr>)> {
    let ctx = e.context();
    if array_node(e) {
        return Ok((ctx.one(), Some(e.clone())));
    }
    if mx::is(e, mx::MatClass::MatMul) {
        let (coefficient, matrices) = mx::matmul::as_coeff_matrices(e)?;
        if coefficient.is_one() {
            return Ok((coefficient, Some(e.clone())));
        }
        let rest = if matrices.len() == 1 {
            matrices[0].clone()
        } else {
            mx::matmul::new(&ctx, matrices, true)?
        };
        return Ok((coefficient, Some(rest)));
    }
    if let Node::Mul(args) = e.node() {
        let mut scalars = Vec::new();
        let mut arrays = Vec::new();
        for arg in args {
            if get_shape(arg)?.is_some_and(|s| s.is_empty()) {
                scalars.push(arg.clone());
            } else {
                arrays.push(arg.clone());
            }
        }
        return Ok(match arrays.len() {
            0 => (e.clone(), None),
            1 => (ctx.mul_(scalars), arrays.pop()),
            _ => (ctx.one(), Some(e.clone())),
        });
    }
    if get_shape(e)?.is_some_and(|s| s.is_empty()) {
        return Ok((e.clone(), None));
    }
    Ok((ctx.one(), Some(e.clone())))
}

pub(super) fn term(e: &Expr) -> Result<(Expr, Vec<Expr>)> {
    let ctx = e.context();
    let mut coefficient = ctx.one();
    let mut arrays = Vec::new();
    let terms = if is(e, A::ArrayTensorProduct) {
        e.args()
    } else {
        std::slice::from_ref(e)
    };
    for term in terms {
        let (c, array) = split(term)?;
        coefficient = ctx.mul_(vec![coefficient, c]);
        arrays.extend(array);
    }
    Ok((coefficient, arrays))
}

pub(super) fn rebuild(ctx: &Context, coefficient: Expr, mut arrays: Vec<Expr>) -> Result<Expr> {
    if arrays.is_empty() {
        return Ok(coefficient);
    }
    if coefficient.is_one() {
        return if arrays.len() == 1 {
            Ok(arrays.remove(0))
        } else {
            product::tensor_product(ctx, arrays)
        };
    }
    if arrays.len() == 1
        && is_matrix_expr(&arrays[0])
        && crate::assume::ask(&coefficient, crate::assume::Fact::Commutative) != Some(false)
    {
        return mx::ops::mul(&coefficient, &arrays[0]);
    }
    arrays.insert(0, coefficient);
    product::tensor_product(ctx, arrays)
}

/// Collect equal coefficient-free factor tuples, retaining insertion order.
pub(super) fn collect(ctx: &Context, args: Vec<Expr>) -> Result<Vec<Expr>> {
    let mut groups: Vec<(Vec<Expr>, Expr)> = Vec::new();
    let mut positions = std::collections::BTreeMap::new();
    for arg in &args {
        let (coefficient, arrays) = term(arg)?;
        if let Some(&index) = positions.get(&arrays) {
            let (_, c): &mut (Vec<Expr>, Expr) = &mut groups[index];
            *c = ctx.add_(vec![c.clone(), coefficient]);
        } else {
            positions.insert(arrays.clone(), groups.len());
            groups.push((arrays, coefficient));
        }
    }
    if groups.len() == args.len() && groups.iter().all(|(_, c)| c.is_one()) {
        return Ok(args);
    }
    groups
        .into_iter()
        .filter(|(_, c)| crate::assume::ask(c, crate::assume::Fact::Zero) != Some(true))
        .map(|(arrays, c)| rebuild(ctx, c, arrays))
        .collect()
}
