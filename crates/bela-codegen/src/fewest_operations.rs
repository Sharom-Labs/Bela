//! The form of a derivative matrix that takes fewer operations once `cse`
//! has shared the common parts.
//!
//! Differentiating entry by entry gives short entries. Forward accumulation
//! over the common subexpressions gives longer ones that have more in common.
//! Which of the two is cheaper depends on the function, so both are built and
//! counted.

use crate::cse::{Cse, CseOptions, cse, cse_with, remember};
use crate::cse_diff::CseDiffContext as _;
use bela_core::matrix_data::Matrix;
use bela_core::{Context, Expr, Result};
use std::collections::HashSet;

/// The rows of the Jacobian of `f` by forward accumulation.
fn forward(ctx: &Context, f: &[Expr], x: &[Expr]) -> Result<Vec<Vec<Expr>>> {
    // A replacement symbol may not be one of the variables.
    let taken: HashSet<Expr> = x.iter().flat_map(|v| ctx.free_symbols(v)).collect();
    let mut names = (0..).map(|n| ctx.symbol(&format!("x{n}")));
    let mut symbols = || Ok(names.find(|s| !taken.contains(s)));
    let parts = cse_with(&[ctx.tuple(f)?], &CseOptions::default(), &mut symbols)?;
    let reduced = parts.reduced[0].args();
    let jacobian = ctx.forward_jacobian_cse(&parts.replacements, reduced, x)?;
    ctx.forward_jacobian_substitute(&jacobian)
}

/// `normal`, the Jacobian of `f` entry by entry, or the one by forward
/// accumulation if that takes fewer operations.
pub fn jacobian(ctx: &Context, normal: Matrix, f: &[Expr], x: &[Expr]) -> Result<Matrix> {
    let Ok(rows) = forward(ctx, f, x) else {
        return Ok(normal);
    };
    let other = rows.into_iter().flatten().collect();
    let other = Matrix::new(normal.rows, normal.cols, other);
    cheaper(ctx, normal, other)
}

/// `normal`, the Hessian of `f` entry by entry (after the rows and columns
/// of any constraints), or the one by forward accumulation of the gradient's
/// if that takes fewer operations.
pub fn hessian(ctx: &Context, normal: Matrix, f: &Expr, x: &[Expr]) -> Result<Matrix> {
    let gradient = forward(ctx, std::slice::from_ref(f), x);
    let Ok(rows) = gradient.and_then(|g| forward(ctx, &g[0], x)) else {
        return Ok(normal);
    };
    let constraints = normal.rows - x.len();
    let mut other = normal.clone();
    for i in 0..x.len() {
        for j in 0..x.len() {
            // The mixed derivatives can differ in form: use one for both.
            other.data[(constraints + i) * normal.cols + constraints + j] =
                rows[i.max(j)][i.min(j)].clone();
        }
    }
    cheaper(ctx, normal, other)
}

fn operations(ctx: &Context, parts: &Cse) -> i64 {
    let replacements = parts.replacements.iter().map(|(_, e)| e);
    replacements
        .chain(parts.reduced.iter().flat_map(|root| root.args()))
        .fold(0, |n, e| n.saturating_add(ctx.count_ops(e)))
}

/// `normal`, unless `other` takes fewer operations. The next `cse` of the
/// result is a lookup.
fn cheaper(ctx: &Context, normal: Matrix, other: Matrix) -> Result<Matrix> {
    let share = |m: &Matrix| -> Result<_> {
        let root = ctx.tuple(&m.data)?;
        let parts = cse(std::slice::from_ref(&root), "x")?;
        Ok((operations(ctx, &parts), root, parts))
    };
    let (n, root, parts) = share(&normal)?;
    if let Ok((fewer, root, parts)) = share(&other)
        && fewer < n
    {
        remember(root, parts);
        return Ok(other);
    }
    remember(root, parts);
    Ok(normal)
}

#[cfg(test)]
#[path = "fewest_operations_tests.rs"]
mod tests;
