//! `ArrayDiagonal`: the diagonal over groups of axes (the diagonal axes go
//! last), and its canonicalization (`_array_diagonal`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::perm::{self, invert};
use super::shape::{get_rank, get_shape, rank, usubrank};
use super::utils::{Pos, diagonal_push_down};
use super::{ArrClass as A, group_tuples, is, is_zero_array, raw, value_error};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `ArrayDiagonal._get_positions_shape(shape, diagonal_indices)`.
pub fn positions_shape(shape: &[Expr], groups: &[Vec<usize>]) -> (Vec<Pos>, Vec<Expr>) {
    let mut pos = vec![];
    let mut out = vec![];
    for (i, s) in shape.iter().enumerate() {
        if !groups.iter().any(|g| g.contains(&i)) {
            pos.push(Pos::Axis(i));
            out.push(s.clone());
        }
    }
    for g in groups {
        pos.push(Pos::Group(g.clone()));
        out.push(shape[g[0]].clone());
    }
    (pos, out)
}

/// `ArrayDiagonal._validate(expr, *diagonal_indices)`.
fn validate(shape: &[Expr], groups: &[Vec<usize>], allow_trivial: bool) -> Result<()> {
    for g in groups {
        if g.iter().any(|&j| j >= shape.len()) {
            return Err(value_error("index is larger than expression shape"));
        }
        let mut dims: Vec<&Expr> = vec![];
        for &j in g {
            if !dims.contains(&&shape[j]) {
                dims.push(&shape[j]);
            }
        }
        if dims.len() != 1 {
            return Err(value_error("diagonalizing indices of different dimensions"));
        }
        if !allow_trivial && g.len() <= 1 {
            return Err(value_error("need at least two axes to diagonalize"));
        }
        let mut seen = g.clone();
        seen.dedup();
        if seen.len() != g.len() {
            return Err(value_error("axis index cannot be repeated"));
        }
    }
    Ok(())
}

/// `ArrayDiagonal(expr, *diagonal_indices, canonicalize=...,
/// allow_trivial_diags=...)`.
pub fn new(
    ctx: &Context,
    expr: &Expr,
    groups: Vec<Vec<usize>>,
    canonicalize: bool,
    allow_trivial: bool,
) -> Result<Expr> {
    let groups: Vec<Vec<usize>> = groups
        .into_iter()
        .map(|mut g| {
            g.sort_unstable();
            g
        })
        .collect();
    if let Some(shape) = get_shape(expr)? {
        validate(&shape, &groups, allow_trivial)?;
    }
    if groups.is_empty() {
        return Ok(expr.clone());
    }
    let mut args = vec![expr.clone()];
    args.extend(group_tuples(ctx, &groups)?);
    let e = raw(ctx, A::ArrayDiagonal, args);
    if canonicalize {
        return self::canonicalize(&e);
    }
    Ok(e)
}

/// `_array_diagonal(expr, *diagonal_indices)`, with
/// `allow_trivial_diags`.
pub fn diagonal(
    ctx: &Context,
    expr: &Expr,
    groups: Vec<Vec<usize>>,
    allow_trivial: bool,
) -> Result<Expr> {
    new(ctx, expr, groups, true, allow_trivial)
}

/// Normalize trivial groups before materializing: the explicit tensor
/// diagonal operation only accepts groups of at least two axes.
pub fn explicit_form(e: &Expr) -> Result<Option<Expr>> {
    if super::groups(e)?.iter().any(|group| group.len() == 1) {
        return canonicalize(e).map(Some);
    }
    Ok(None)
}

/// `ArrayDiagonal._canonicalize()`.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let expr = &e.args()[0];
    let groups = super::groups(e)?;
    if groups.iter().any(|g| g.len() == 1) {
        let short: Vec<Vec<usize>> = groups.iter().filter(|g| g.len() > 1).cloned().collect();
        let rank1 = rank(e)?;
        let rank3 = rank1 - groups.len();
        let mut inv = vec![];
        let mut counter = 0;
        for p in diagonal_push_down(&short, &(0..rank1).collect::<Vec<_>>(), rank(expr)?) {
            match p {
                Some(Pos::Axis(i)) => {
                    if let Some(t) = groups.iter().rposition(|g| g.len() == 1 && g[0] == i) {
                        inv.push(rank3 + t);
                    } else {
                        inv.push(counter);
                        counter += 1;
                    }
                }
                Some(Pos::Group(g)) => {
                    let t = groups
                        .iter()
                        .rposition(|x| *x == g)
                        .ok_or_else(|| Error::Key(format!("{g:?}")))?;
                    inv.push(rank3 + t);
                }
                None => return Err(Error::Key("None".into())),
            }
        }
        let p = invert(&inv);
        let inner = if short.is_empty() {
            expr.clone()
        } else {
            diagonal(&ctx, expr, short, false)?
        };
        return super::permute::permute_dims(&ctx, &inner, &p);
    }
    if is(expr, A::ArrayAdd) {
        let args = expr
            .args()
            .iter()
            .map(|a| diagonal(&ctx, a, groups.clone(), false))
            .collect::<Result<Vec<_>>>()?;
        return super::add::array_add(&ctx, args);
    }
    if is(expr, A::ArrayDiagonal) {
        return flatten(expr, &groups);
    }
    if is(expr, A::PermuteDims) {
        return denest_permute(expr, &groups);
    }
    if is_zero_array(expr) {
        let shape = get_shape(expr)?.unwrap_or_default();
        return super::elements::zero_array(&ctx, positions_shape(&shape, &groups).1);
    }
    new(&ctx, expr, groups, false, false)
}

/// `ArrayDiagonal._flatten(expr, *outer_diagonal_indices)`: a diagonal of
/// a diagonal as one.
fn flatten(expr: &Expr, outer: &[Vec<usize>]) -> Result<Expr> {
    let ctx = expr.context();
    let inner = super::groups(expr)?;
    let inner_positions = super::utils::diagonal_positions(usubrank(expr)?, &inner);
    let outer_positions = super::utils::diagonal_positions(inner_positions.len(), outer);
    let mut groups = vec![];
    for position in outer_positions {
        let (axes, mut is_group) = match position {
            Pos::Axis(axis) => (vec![axis], false),
            Pos::Group(axes) => (axes, true),
        };
        let mut mapped = vec![];
        for axis in axes {
            match inner_positions.get(axis) {
                Some(Pos::Axis(axis)) => mapped.push(*axis),
                Some(Pos::Group(axes)) => {
                    mapped.extend(axes);
                    is_group = true;
                }
                None => return Err(Error::Index("list index out of range".into())),
            }
        }
        if is_group {
            groups.push(mapped);
        }
    }
    diagonal(&ctx, &expr.args()[0], groups, false)
}

/// The shifts of `_flatten` and `_get_index_shifts`: for each outer free
/// axis, how many inner axes come before it.
pub(crate) fn shifts_of(inner: &[Vec<usize>], total_rank: usize) -> Vec<usize> {
    let mut all: Vec<usize> = inner.iter().flatten().copied().collect();
    all.sort_unstable();
    let inner_rank = all.len();
    let outer_rank = total_rank.saturating_sub(inner_rank);
    let mut shifts = vec![0; outer_rank];
    let mut counter = 0;
    let mut pointer = 0;
    for s in shifts.iter_mut() {
        while pointer < inner_rank && counter >= all[pointer] {
            counter += 1;
            pointer += 1;
        }
        *s += pointer;
        counter += 1;
    }
    shifts
}

/// `ArrayDiagonal._ArrayDiagonal_denest_PermuteDims`: the diagonal taken
/// before the permutation.
fn denest_permute(expr: &Expr, groups: &[Vec<usize>]) -> Result<Expr> {
    let ctx = expr.context();
    let p = perm::af_of(&expr.args()[1])?;
    let back: Vec<Vec<usize>> = groups
        .iter()
        .map(|g| g.iter().map(|&j| p[j]).collect())
        .collect();
    let r = get_rank(expr)?.max(0) as usize;
    let nondiag: Vec<usize> = (0..r)
        .filter(|i| !groups.iter().any(|g| g.contains(i)))
        .collect();
    let back_nondiag: Vec<usize> = nondiag.iter().map(|&i| p[i]).collect();
    let mut sorted = back_nondiag.clone();
    sorted.sort_unstable();
    let mut q: Vec<usize> = back_nondiag
        .iter()
        .map(|i| sorted.iter().position(|x| x == i).unwrap())
        .collect();
    let shift = q.len();
    q.extend((0..back.len()).map(|i| i + shift));
    let d = diagonal(&ctx, &expr.args()[0], back, false)?;
    super::permute::permute_dims(&ctx, &d, &q)
}
