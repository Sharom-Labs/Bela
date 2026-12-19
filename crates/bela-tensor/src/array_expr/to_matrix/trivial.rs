//! `_remove_trivial_dims`: the axes of dimension one dropped from a
//! recognized expression (vectors multiplied into matrix products, 1x1
//! matrices as scalars, identity matrices removed), and the axes removed.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::perm::{self, invert};
use super::super::shape::{get_rank, get_shape, rank, shape_of};
use super::super::utils::{contraction_push_up, cumulative};
use super::super::{
    ArrClass as A, class, contraction, diagonal, elements, is, is_matrix_expr, permute, product,
};
use super::recognize::{
    contraction_to_diagonal_multiple_identity, remove_diagonalized_identity_matrices,
    remove_identity_matrices,
};
use super::{a2m_add, a2m_tensor_product, a2m_transpose, array2matrix, req};
use crate::error::{Error, Result};
use crate::expr::Expr;
use bela_matrices::MatClass as M;
use bela_matrices::expressions as mx;

/// `_combine_removed(dim, removed1, removed2)`: two successive removals of
/// axes as one.
pub fn combine_removed(removed1: &[usize], removed2: &[usize]) -> Vec<usize> {
    let mut r1 = removed1.to_vec();
    r1.sort_unstable();
    let mut r2 = removed2.to_vec();
    r2.sort_unstable();
    let (mut i, mut j) = (0, 0);
    let mut out = vec![];
    loop {
        if j >= r2.len() {
            out.extend_from_slice(&r1[i..]);
            break;
        } else if i < r1.len() && r1[i] <= i + r2[j] {
            out.push(r1[i]);
            i += 1;
        } else {
            out.push(i + r2[j]);
            j += 1;
        }
    }
    out
}

fn shape_vec(e: &Expr) -> Result<Vec<Expr>> {
    Ok(shape_of(e)?.unwrap_or_default())
}

fn is_1x1(s: &[Expr]) -> bool {
    s.len() == 2 && s[0].is_one() && s[1].is_one()
}

/// `_remove_trivial_dims(expr)`.
pub fn remove_trivial_dims(e: &Expr) -> Result<(Expr, Vec<usize>)> {
    match class(e) {
        Some(A::ArrayTensorProduct) => tensor_product(e),
        Some(A::ArrayAdd) => {
            let mut newargs = vec![];
            let mut removed = vec![];
            for a in e.args() {
                let (x, r) = remove_trivial_dims(a)?;
                newargs.push(x);
                removed.push(r);
            }
            let mut shapes: Vec<Option<Vec<Expr>>> = vec![];
            for x in &newargs {
                let key = get_shape(x)?;
                if !shapes.contains(&key) {
                    shapes.push(key);
                }
            }
            if shapes.len() > 1 {
                return Ok((e.clone(), vec![]));
            }
            if removed.is_empty() {
                return Ok((e.clone(), vec![]));
            }
            let r = removed.remove(0);
            Ok((a2m_add(&e.context(), newargs)?, r))
        }
        Some(A::PermuteDims) => {
            let ctx = e.context();
            let (sub, subremoved) = remove_trivial_dims(&e.args()[0])?;
            let p = perm::af_of(&e.args()[1])?;
            let pinv = invert(&p);
            let mut shift = vec![];
            let mut acc = 0;
            for i in 0..p.len() {
                if subremoved.contains(&i) {
                    acc += 1;
                }
                shift.push(acc);
            }
            let mut premoved: Vec<usize> = subremoved.iter().map(|&i| pinv[i]).collect();
            let p2: Vec<i64> = p
                .iter()
                .filter(|x| !subremoved.contains(x))
                .map(|&x| (x - shift[x]) as i64)
                .collect();
            let q = perm::from_array(&p2)?;
            let mut newexpr = permute::permute_dims(&ctx, &sub, &q)?;
            premoved.sort_unstable();
            if newexpr != *e {
                let (n, r2) = remove_trivial_dims(&req(array2matrix(&newexpr)?)?)?;
                newexpr = n;
                premoved = combine_removed(&premoved, &r2);
            }
            Ok((newexpr, premoved))
        }
        Some(A::ArrayContraction) => contraction_dims(e),
        Some(A::ArrayDiagonal) => diagonal_dims(e),
        Some(A::ArrayElementwiseApplyFunc) => {
            let (sub, removed) = remove_trivial_dims(&e.args()[1])?;
            Ok((
                elements::apply_func(&e.context(), &e.args()[0], &sub)?,
                removed,
            ))
        }
        _ if mx::is(e, M::ElementwiseApplyFunction) => {
            let (sub, removed) = remove_trivial_dims(&e.args()[1])?;
            if is_matrix_expr(&sub) && is_1x1(&shape_vec(&sub)?) {
                let removed = combine_removed(&removed, &[0, 1]);
                // Apply a scalar function to the held scalar entry, not to
                // a 1x1 matrix object and not to an eagerly expanded sum.
                let ctx = e.context();
                let entry = mx::matexpr::element(&ctx, &sub, &ctx.zero(), &ctx.zero())?;
                return Ok((mx::applyfunc::apply(&e.args()[0], &entry)?, removed));
            }
            Ok((
                super::super::elements::elementwise_apply(&e.context(), &e.args()[0], &sub)?,
                removed,
            ))
        }
        _ => Ok((e.clone(), vec![])),
    }
}

/// `_remove_trivial_dims` of an `ArrayTensorProduct`: vectors of the same
/// dimension multiplied as outer products, 1x1 matrices as scalars.
fn tensor_product(e: &Expr) -> Result<(Expr, Vec<usize>)> {
    let ctx = e.context();
    let args = e.args();
    let ranks = args.iter().map(rank).collect::<Result<Vec<_>>>()?;
    let cumul = cumulative(&ranks);
    let mut removed: Vec<usize> = vec![];
    let mut newargs: Vec<Expr> = vec![];
    // The pending matrix's retained ORIGINAL axes, not its tensor-factor
    // index: recursive conversions may already have removed some axes.
    let mut pending: Option<(Expr, [usize; 2])> = None;
    for (i, arg0) in args.iter().enumerate() {
        let mut range: Vec<usize> = (cumul[i]..cumul[i + 1]).collect();
        if is(arg0, A::OneArray) {
            removed.extend(&range);
            continue;
        }
        let (arg, rem) = remove_trivial_dims(arg0)?;
        let original_removed: Vec<usize> = rem.iter().map(|&j| range[j]).collect();
        removed.extend(&original_removed);
        range.retain(|j| !original_removed.contains(j));
        if !is_matrix_expr(&arg) || !shape_vec(&arg)?.iter().any(Expr::is_one) {
            newargs.push(arg);
            pending = None;
            continue;
        }
        let shape = shape_vec(&arg)?;
        if mx::special::is_identity(&arg) == Some(true) && is_1x1(&shape) {
            removed.extend(&range);
            continue;
        }
        if is_1x1(&shape) {
            let (arg, _) = remove_trivial_dims(&arg)?;
            match newargs.last() {
                None => {
                    newargs.push(arg);
                    pending = Some((ctx.one(), [range[0], range[1]]));
                }
                Some(last)
                    if get_shape(last)?
                        .unwrap_or_default()
                        .iter()
                        .any(Expr::is_one) =>
                {
                    let ls = shape_vec(last)?;
                    let n = if ls[1].is_one() {
                        super::super::times(last, &arg)?
                    } else {
                        super::super::times(&arg, last)?
                    };
                    *newargs.last_mut().unwrap() = n;
                    removed.extend(&range);
                }
                Some(_) => {
                    newargs.push(arg);
                    pending = Some((ctx.one(), [range[0], range[1]]));
                }
            }
        } else if shape.iter().any(Expr::is_one) {
            let k = shape.iter().find(|s| !s.is_one()).unwrap().clone();
            match &pending {
                None => {
                    pending = Some((k, [range[0], range[1]]));
                    newargs.push(arg.clone());
                }
                Some((pk, previous_axes)) if pk.is_one() => {
                    let previous = newargs.last().unwrap();
                    let combined = if shape[0].is_one() {
                        super::super::times(previous, &arg)?
                    } else {
                        super::super::times(&arg, previous)?
                    };
                    removed.extend(previous_axes);
                    *newargs.last_mut().unwrap() = combined;
                    pending = Some((k, [range[0], range[1]]));
                }
                Some((pk, previous_axes)) if *pk == k => {
                    let mut prev = newargs.last().unwrap().clone();
                    let d1 = if shape_vec(&prev)?[0].is_one() {
                        prev = a2m_transpose(&prev)?;
                        previous_axes[0]
                    } else {
                        previous_axes[1]
                    };
                    let mut arg = arg.clone();
                    let d2 = if shape[1].is_one() {
                        arg = a2m_transpose(&arg)?;
                        range[1]
                    } else {
                        range[0]
                    };
                    *newargs.last_mut().unwrap() = super::super::times(&prev, &arg)?;
                    pending = None;
                    removed.extend([d1, d2]);
                }
                Some(_) => {
                    newargs.push(arg.clone());
                    pending = Some((k, [range[0], range[1]]));
                }
            }
        } else {
            newargs.push(arg);
            pending = None;
        }
    }
    let mut newexpr = a2m_tensor_product(&ctx, newargs)?;
    removed.sort_unstable();
    removed.dedup();
    if is(&newexpr, A::ArrayTensorProduct) {
        let (n, r2) = find_trivial_matrices_rewrite(&newexpr)?;
        newexpr = n;
        removed = combine_removed(&removed, &r2);
    }
    if is(&newexpr, A::ArrayTensorProduct) {
        let (n, r2) = find_trivial_kronecker_products_broadcast(&newexpr)?;
        newexpr = n;
        removed = combine_removed(&removed, &r2);
    }
    Ok((newexpr, removed))
}

/// `_find_trivial_matrices_rewrite(expr)`: 1x1 matrices of a product moved
/// into a matrix product through a column vector.
fn find_trivial_matrices_rewrite(e: &Expr) -> Result<(Expr, Vec<usize>)> {
    let ctx = e.context();
    let mut trivial = vec![];
    let mut pos: Option<usize> = None;
    let mut first: Option<Expr> = None;
    let mut second: Option<Expr> = None;
    let mut removed = vec![];
    let mut counter = 0usize;
    let mut args: Vec<Option<Expr>> = e.args().iter().cloned().map(Some).collect();
    for (i, arg) in e.args().iter().enumerate() {
        if is_matrix_expr(arg) {
            if is_1x1(&shape_vec(arg)?) {
                trivial.push(arg.clone());
                args[i] = None;
                removed.extend([counter, counter + 1]);
            } else if pos.is_none() && mx::is(arg, M::MatMul) {
                let margs = arg.args();
                for (j, x) in margs.iter().enumerate() {
                    if is_matrix_expr(x) && shape_vec(x)?[1].is_one() {
                        pos = Some(i);
                        first = Some(mx::matmul::new(&ctx, margs[..=j].to_vec(), true)?);
                        second = Some(mx::matmul::new(&ctx, margs[j + 1..].to_vec(), true)?);
                        break;
                    }
                }
            }
        }
        counter += get_rank(arg)?.max(0) as usize;
    }
    let Some(pos) = pos else {
        return Ok((e.clone(), vec![]));
    };
    let mid = mx::matmul::new(&ctx, trivial, true)?;
    let prod = super::super::times(
        &super::super::times(&first.unwrap(), &mid)?,
        &second.unwrap(),
    )?;
    args[pos] = Some(ctx.doit(&prod)?);
    let tp = product::tensor_product(&ctx, args.into_iter().flatten().collect())?;
    Ok((tp, removed))
}

/// `_find_trivial_kronecker_products_broadcast(expr)`: 1x1 matrices next
/// to matrices as Kronecker products.
fn find_trivial_kronecker_products_broadcast(e: &Expr) -> Result<(Expr, Vec<usize>)> {
    let ctx = e.context();
    let mut newargs: Vec<Expr> = vec![];
    let mut removed: Vec<usize> = vec![];
    let mut count = 0usize;
    for arg in e.args() {
        count += get_rank(arg)?.max(0) as usize;
        let shape = get_shape(arg)?.unwrap_or_default();
        let range: Vec<usize> = (1..=shape.len()).rev().map(|i| count - i).collect();
        let last_shape = match newargs.last() {
            Some(l) => Some(get_shape(l)?.unwrap_or_default()),
            None => None,
        };
        if is_1x1(&shape)
            && last_shape
                .as_ref()
                .is_some_and(|s| !s.iter().any(Expr::is_one))
            && newargs.last().is_some_and(is_matrix_expr)
            && is_matrix_expr(arg)
        {
            let k = mx::kronecker::new(&ctx, vec![newargs.pop().unwrap(), arg.clone()], true)?;
            newargs.push(k);
            removed.extend(range);
        } else if !shape.iter().any(Expr::is_one) && last_shape.as_ref().is_some_and(|s| is_1x1(s))
        {
            let k = mx::kronecker::new(&ctx, vec![newargs.pop().unwrap(), arg.clone()], true)?;
            newargs.push(k);
            let lo = *range
                .iter()
                .min()
                .ok_or_else(|| Error::InvalidArgument("min() arg is an empty sequence".into()))?;
            let prev: Vec<usize> = (0..lo).filter(|i| !removed.contains(i)).collect();
            removed.extend(&prev[prev.len().saturating_sub(2)..]);
        } else {
            newargs.push(arg.clone());
        }
    }
    Ok((product::tensor_product(&ctx, newargs)?, removed))
}

/// `_remove_trivial_dims` of an `ArrayContraction`.
fn contraction_dims(e: &Expr) -> Result<(Expr, Vec<usize>)> {
    let ctx = e.context();
    let (new_expr, removed0) = contraction_to_diagonal_multiple_identity(e)?;
    if new_expr != *e {
        let (n2, r1) = remove_trivial_dims(&req(array2matrix(&new_expr)?)?)?;
        return Ok((n2, combine_removed(&removed0, &r1)));
    }
    let (expr, removed1) = remove_identity_matrices(e)?;
    if !is(&expr, A::ArrayContraction) {
        let (e2, r2) = remove_trivial_dims(&expr)?;
        return Ok((e2, combine_removed(&removed1, &r2)));
    }
    let inner = &expr.args()[0];
    let (newexpr, removed2) = remove_trivial_dims(inner)?;
    let r = rank(inner)?;
    let mut shifts = vec![];
    let mut acc = 0;
    for i in 0..r {
        if removed2.contains(&i) {
            acc += 1;
        }
        shifts.push(acc);
    }
    let groups = super::super::groups(&expr)?;
    let flat: Vec<usize> = groups.iter().flatten().copied().collect();
    let new_groups: Vec<Vec<usize>> = groups
        .iter()
        .map(|g| {
            g.iter()
                .filter(|j| !removed2.contains(j))
                .map(|&j| j - shifts[j])
                .collect::<Vec<_>>()
        })
        .filter(|g| !g.is_empty())
        .collect();
    let removed2: Vec<usize> = removed2.into_iter().filter(|i| !flat.contains(i)).collect();
    let removed2: Vec<usize> = contraction_push_up(&groups, &removed2)
        .into_iter()
        .map(|x| x.ok_or_else(|| Error::Type("None in removed axes".into())))
        .collect::<Result<_>>()?;
    let removed = combine_removed(&removed1, &removed2);
    Ok((
        contraction::contraction(&ctx, &newexpr, new_groups)?,
        removed,
    ))
}

/// `_remove_trivial_dims` of an `ArrayDiagonal`.
fn diagonal_dims(e: &Expr) -> Result<(Expr, Vec<usize>)> {
    let ctx = e.context();
    let inner = &e.args()[0];
    let (newexpr, mut removed) = remove_trivial_dims(inner)?;
    let r = rank(inner)?;
    let mut shifts = vec![0];
    let mut acc = 0;
    for i in 0..r {
        if removed.contains(&i) {
            acc += 1;
        }
        shifts.push(acc);
    }
    let groups = super::super::groups(e)?;
    let mut map: Vec<(Vec<usize>, Vec<usize>)> = vec![];
    for g in &groups {
        let new: Vec<usize> = g.iter().filter(|j| !removed.contains(j)).copied().collect();
        match map.iter_mut().find(|(k, _)| k == g) {
            Some((_, v)) => *v = new,
            None => map.push((g.clone(), new)),
        }
    }
    for (old, new) in &map {
        if new.len() == 1 {
            removed.retain(|i| !old.contains(i));
        }
    }
    let new_diags: Vec<Vec<usize>> = map
        .iter()
        .map(|(_, new)| new.iter().map(|&j| j - shifts[j]).collect::<Vec<_>>())
        .filter(|g| !g.is_empty())
        .collect();
    let up = super::super::utils::diagonal_push_up(&groups, &removed, r);
    let mut removed: Vec<usize> = up
        .into_iter()
        .map(|x| x.ok_or_else(|| Error::Type("None in removed axes".into())))
        .collect::<Result<_>>()?;
    removed.sort_unstable();
    removed.dedup();
    let newexpr2 = if new_diags.is_empty() {
        newexpr
    } else {
        diagonal::diagonal(&ctx, &newexpr, new_diags, true)?
    };
    if is(&newexpr2, A::ArrayDiagonal) {
        let (e3, r2) = remove_diagonalized_identity_matrices(&newexpr2)?;
        return Ok((e3, combine_removed(&removed, &r2)));
    }
    Ok((newexpr2, removed))
}
