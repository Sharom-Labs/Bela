//! `PermuteDims`: a permutation of the axes of an array, and its
//! canonicalization (`_permute_dims`), which sinks permutations into
//! tensor products and contractions.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashSet;

use super::perm::{self, invert};
use super::shape::{get_rank, get_shape, ucodegen_subranks, usubranks};
use super::utils::{contraction_push_up, cumulative};
use super::{ArrClass as A, is, is_zero_array, raw, value_error};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `PermuteDims(expr, permutation, canonicalize=...)`, the permutation in
/// array form.
pub fn new(ctx: &Context, expr: &Expr, af: &[usize], canonicalize: bool) -> Result<Expr> {
    // `Permutation(permutation)`'s checks come first.
    let mut sorted = af.to_vec();
    sorted.sort_unstable();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return Err(value_error("there were repeated elements."));
    }
    if sorted.iter().enumerate().any(|(i, &v)| i != v) {
        return Err(value_error(&format!(
            "Integers 0 through {} must be present.",
            sorted.last().copied().unwrap_or(0)
        )));
    }
    let rank = get_rank(expr)?;
    if af.len() as i64 != rank {
        return Err(value_error(
            "Permutation size must be the length of the shape of expr",
        ));
    }
    let e = raw(
        ctx,
        A::PermuteDims,
        vec![expr.clone(), perm::node(ctx, af)?],
    );
    if canonicalize {
        return self::canonicalize(&e);
    }
    Ok(e)
}

/// `_permute_dims(expr, permutation)`.
pub fn permute_dims(ctx: &Context, expr: &Expr, af: &[usize]) -> Result<Expr> {
    new(ctx, expr, af, true)
}

/// `PermuteDims._get_permutation_from_index_orders(old, new, dim)`.
pub fn from_index_orders<K: Eq + std::hash::Hash + Clone>(
    old: &[K],
    new: &[K],
    dim: i64,
) -> Result<Vec<usize>> {
    let snew: HashSet<&K> = new.iter().collect();
    let sold: HashSet<&K> = old.iter().collect();
    if snew.len() as i64 != dim {
        return Err(value_error("wrong number of indices in index_order_new"));
    }
    if sold.len() as i64 != dim {
        return Err(value_error("wrong number of indices in index_order_old"));
    }
    if snew.symmetric_difference(&sold).next().is_some() {
        return Err(value_error(
            "index_order_new and index_order_old must have the same indices",
        ));
    }
    Ok(new
        .iter()
        .map(|i| old.iter().position(|o| o == i).unwrap())
        .collect())
}

/// `PermuteDims._canonicalize()`.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut expr = e.args()[0].clone();
    let mut p = perm::af_of(&e.args()[1])?;
    if is(&expr, A::PermuteDims) {
        p = perm::mul(&p, &perm::af_of(&expr.args()[1])?);
        expr = expr.args()[0].clone();
    }
    if is(&expr, A::ArrayContraction) {
        (expr, p) = denest_contraction(&expr, &p)?;
    }
    if is(&expr, A::ArrayTensorProduct) {
        (expr, p) = denest_tensor_product(&expr, &p)?;
    }
    if is_zero_array(&expr) {
        let shape = get_shape(&expr)?.unwrap_or_default();
        return super::elements::zero_array(&ctx, p.iter().map(|&i| shape[i].clone()).collect());
    }
    let mut sorted = p.clone();
    sorted.sort_unstable();
    if p == sorted {
        return Ok(expr);
    }
    new(&ctx, &expr, &p, false)
}

/// `PermuteDims._PermuteDims_denestarg_ArrayTensorProduct`: the arguments
/// of the product sorted by where the permutation sends their axes.
fn denest_tensor_product(expr: &Expr, p: &[usize]) -> Result<(Expr, Vec<usize>)> {
    let ctx = expr.context();
    let image = invert(p);
    let args = expr.args();
    let cumul = cumulative(&ucodegen_subranks(expr)?);
    let comps: Vec<Vec<usize>> = (0..args.len())
        .map(|i| image[cumul[i]..cumul[i + 1]].to_vec())
        .collect();
    let mut ps: Vec<(usize, Vec<usize>)> = comps
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut c = c.clone();
            c.sort_unstable();
            (i, c)
        })
        .collect();
    ps.sort_by(|a, b| a.1.cmp(&b.1));
    let order: Vec<usize> = ps.iter().map(|x| x.0).collect();
    let sorted_args: Vec<Expr> = order.iter().map(|&i| args[i].clone()).collect();
    let flat: Vec<usize> = order.iter().flat_map(|&i| comps[i].clone()).collect();
    let tp = super::product::tensor_product(&ctx, sorted_args)?;
    Ok((tp, invert(&flat)))
}

/// `PermuteDims._PermuteDims_denestarg_ArrayContraction`: the arguments of
/// the contracted product sorted by where the permutation sends their free
/// axes.
fn denest_contraction(expr: &Expr, p: &[usize]) -> Result<(Expr, Vec<usize>)> {
    let ctx = expr.context();
    let inner = &expr.args()[0];
    if !is(inner, A::ArrayTensorProduct) {
        return Ok((expr.clone(), p.to_vec()));
    }
    let args = inner.args();
    let subranks: Vec<usize> = args.iter().map(super::shape::rank).collect::<Result<_>>()?;
    let groups = super::groups(expr)?;
    let flat: Vec<usize> = groups.iter().flatten().copied().collect();
    let cumul = cumulative(&subranks);
    let image = invert(p);
    let mut blocks_up: Vec<Vec<usize>> = vec![];
    let mut counter = 0;
    for i in 0..subranks.len() {
        let mut current = vec![];
        for j in cumul[i]..cumul[i + 1] {
            if flat.contains(&j) {
                continue;
            }
            current.push(image[counter]);
            counter += 1;
        }
        blocks_up.push(current);
    }
    let esub = usubranks(inner)?;
    let index_blocks: Vec<Vec<usize>> = (0..esub.len())
        .map(|i| (cumul[i]..cumul[i + 1]).collect())
        .collect();
    let inv = invert(p);
    let permuted: Vec<Vec<usize>> = index_blocks
        .iter()
        .map(|b| {
            contraction_push_up(&groups, b)
                .into_iter()
                .flatten()
                .map(|j| inv[j])
                .collect()
        })
        .collect();
    let mut keys: Vec<(usize, Vec<usize>)> = permuted.into_iter().enumerate().collect();
    keys.sort_by(|a, b| a.1.cmp(&b.1));
    let order: Vec<usize> = keys.iter().map(|k| k.0).collect();
    let new_blocks: Vec<usize> = order
        .iter()
        .flat_map(|&i| index_blocks[i].clone())
        .collect();
    let new_index = invert(&new_blocks);
    let new_args: Vec<Expr> = order.iter().map(|&i| args[i].clone()).collect();
    let new_groups: Vec<Vec<usize>> = groups
        .iter()
        .map(|g| g.iter().map(|&j| new_index[j]).collect())
        .collect();
    let tp = super::product::tensor_product(&ctx, new_args)?;
    let new_expr = super::contraction::contraction(&ctx, &tp, new_groups)?;
    let flat_up: Vec<usize> = order.iter().flat_map(|&k| blocks_up[k].clone()).collect();
    Ok((new_expr, invert(&flat_up)))
}

/// `PermuteDims._check_if_there_are_closed_cycles`: the cycles acting
/// within one argument of the product sunk into it.
fn closed_cycles(expr: &Expr, p: &[usize]) -> Result<(Expr, Vec<usize>)> {
    let ctx = expr.context();
    let mut args: Vec<Expr> = expr.args().to_vec();
    let cum = cumulative(&ucodegen_subranks(expr)?);
    let mut keep: Vec<Vec<usize>> = vec![];
    for cycle in perm::cyclic_form(p) {
        let (lo, hi) = (*cycle.iter().min().unwrap(), *cycle.iter().max().unwrap());
        let mut sunk = false;
        for j in 0..cum.len() - 1 {
            if lo >= cum[j] && hi < cum[j + 1] {
                let local: Vec<usize> = cycle.iter().map(|k| k - cum[j]).collect();
                let q = perm::from_cycles(&[local], None)?;
                args[j] = permute_dims(&ctx, &args[j], &q)?;
                sunk = true;
                break;
            }
        }
        if !sunk {
            keep.push(cycle);
        }
    }
    let tp = super::product::tensor_product(&ctx, args)?;
    Ok((tp, perm::from_cycles(&keep, Some(p.len()))?))
}

/// `PermuteDims._nest_permutation(expr, permutation)`: the permutation
/// moved into its expression, `None` if it can't be.
pub fn nest(expr: &Expr, p: &[usize]) -> Result<Option<Expr>> {
    let ctx = expr.context();
    if is(expr, A::ArrayTensorProduct) {
        let (tp, q) = closed_cycles(expr, p)?;
        return permute_dims(&ctx, &tp, &q).map(Some);
    }
    if is(expr, A::ArrayContraction) {
        let cycles = perm::cyclic_form(p);
        let shifts = super::contraction::index_shifts(expr)?;
        let newcycles: Vec<Vec<usize>> = cycles
            .iter()
            .map(|c| c.iter().map(|&j| shifts[j] + j).collect())
            .collect();
        let q = perm::from_cycles(&newcycles, None)?;
        let groups: Vec<Vec<usize>> = super::groups(expr)?
            .iter()
            .map(|g| {
                g.iter()
                    .map(|&j| {
                        q.get(j).copied().ok_or_else(|| {
                            crate::error::Error::Index("list index out of range".into())
                        })
                    })
                    .collect::<Result<_>>()
            })
            .collect::<Result<_>>()?;
        let pd = new(&ctx, &expr.args()[0], &q, false)?;
        return super::contraction::contraction(&ctx, &pd, groups).map(Some);
    }
    if is(expr, A::ArrayAdd) {
        let args = expr
            .args()
            .iter()
            .map(|a| new(&ctx, a, p, false))
            .collect::<Result<Vec<_>>>()?;
        return super::add::array_add(&ctx, args).map(Some);
    }
    Ok(None)
}

/// `nest_permutation(expr)`.
pub fn nest_permutation(e: &Expr) -> Result<Expr> {
    if !is(e, A::PermuteDims) {
        return Ok(e.clone());
    }
    let p = perm::af_of(&e.args()[1])?;
    Ok(nest(&e.args()[0], &p)?.unwrap_or_else(|| e.clone()))
}
