//! `ArrayContraction`: the contraction (trace) over groups of axes, and its
//! canonicalization (`_array_contraction`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::editor::{ArgE, Editor};
use super::perm::{self, invert};
use super::shape::{get_rank, get_shape, rank, ucodegen_subranks, usubrank};
use super::utils::{
    Pos, contraction_push_up, cumulative, diagonal_push_down, diagonal_push_up,
    mapping_from_subranks, sort_contraction_indices,
};
use super::{ArrClass as A, group_tuples, is, is_zero_array, raw, value_error};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `ArrayContraction._validate(expr, *contraction_indices)`.
fn validate(expr: &Expr, groups: &[Vec<usize>]) -> Result<()> {
    let Some(shape) = get_shape(expr)? else {
        return Ok(());
    };
    let minus_one = expr.context().int(-1);
    for g in groups {
        let mut dims: Vec<&Expr> = vec![];
        for &j in g {
            let s = shape
                .get(j)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
            if *s != minus_one && !dims.contains(&s) {
                dims.push(s);
            }
        }
        if dims.len() != 1 {
            return Err(value_error("contracting indices of different dimensions"));
        }
    }
    Ok(())
}

/// `ArrayContraction(expr, *contraction_indices, canonicalize=...)`.
pub fn new(
    ctx: &Context,
    expr: &Expr,
    groups: Vec<Vec<usize>>,
    canonicalize: bool,
) -> Result<Expr> {
    let groups = sort_contraction_indices(&groups);
    super::shape::subranks(expr)?;
    validate(expr, &groups)?;
    let mut args = vec![expr.clone()];
    args.extend(group_tuples(ctx, &groups)?);
    let e = raw(ctx, A::ArrayContraction, args);
    if canonicalize {
        return self::canonicalize(&e);
    }
    Ok(e)
}

/// `_array_contraction(expr, *contraction_indices)`.
pub fn contraction(ctx: &Context, expr: &Expr, groups: Vec<Vec<usize>>) -> Result<Expr> {
    new(ctx, expr, groups, true)
}

/// `ArrayContraction._canonicalize()`.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut expr = e.args()[0].clone();
    let mut groups = super::groups(e)?;
    if groups.is_empty() {
        return Ok(expr);
    }
    if is(&expr, A::ArraySum) {
        let body = contraction(&ctx, &expr.args()[0], groups)?;
        return ctx.limits_new(crate::array_expr::sum_head(), &body, &expr.args()[1..], 1);
    }
    if is(&expr, A::ArrayContraction) {
        return flatten(&expr, &groups);
    }
    if is_zero_array(&expr) {
        let flat: Vec<usize> = groups.iter().flatten().copied().collect();
        let shape: Vec<Expr> = get_shape(&expr)?
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .filter(|(i, _)| !flat.contains(i))
            .map(|(_, s)| s)
            .collect();
        return super::elements::zero_array(&ctx, shape);
    }
    if is(&expr, A::PermuteDims) {
        return denest_permute(&expr, &groups);
    }
    if is(&expr, A::ArrayTensorProduct) {
        (expr, groups) = sort_fully_contracted_args(&expr, groups)?;
        (expr, groups) = lower_contraction_to_addends(&expr, groups)?;
        if groups.is_empty() {
            return Ok(expr);
        }
    }
    if is(&expr, A::ArrayDiagonal) {
        return denest_diagonal(&expr, &groups);
    }
    if is(&expr, A::ArrayAdd) {
        let args = expr
            .args()
            .iter()
            .map(|a| contraction(&ctx, a, groups.clone()))
            .collect::<Result<Vec<_>>>()?;
        return super::add::array_add(&ctx, args);
    }
    // A singleton-axis sum has one term, but still REMOVES its axis.
    // Preserve that shape change with a reshape (master #30132).
    if let Some(shape) = get_shape(&expr)? {
        let trivial = |g: &Vec<usize>| g.len() == 1 && shape[g[0]].is_one();
        if groups.iter().any(trivial) {
            let output_shape: Vec<Expr> = shape
                .iter()
                .enumerate()
                .filter(|(i, _)| !groups.iter().any(|g| g.contains(i)))
                .map(|(_, dimension)| dimension.clone())
                .collect();
            if !output_shape.is_empty() {
                let remaining = groups.iter().filter(|g| !trivial(g)).cloned().collect();
                let result = contraction(&ctx, &expr, remaining)?;
                if get_shape(&result)?.as_ref() == Some(&output_shape) {
                    return Ok(result);
                }
                return super::elements::reshape(&ctx, &result, output_shape);
            }
        }
    }
    new(&ctx, &expr, groups, false)
}

/// `ArrayContraction._get_index_shifts(expr)`.
pub fn index_shifts(expr: &Expr) -> Result<Vec<usize>> {
    Ok(super::diagonal::shifts_of(
        &super::groups(expr)?,
        usubrank(expr)?,
    ))
}

/// `ArrayContraction._convert_outer_indices_to_inner_indices`.
fn outer_to_inner(expr: &Expr, outer: &[Vec<usize>]) -> Result<Vec<Vec<usize>>> {
    let shifts = index_shifts(expr)?;
    outer
        .iter()
        .map(|g| {
            g.iter()
                .map(|&j| {
                    shifts
                        .get(j)
                        .map(|s| s + j)
                        .ok_or_else(|| Error::Index("list index out of range".into()))
                })
                .collect()
        })
        .collect()
}

/// `ArrayContraction._flatten(expr, *outer_contraction_indices)`.
fn flatten(expr: &Expr, outer: &[Vec<usize>]) -> Result<Expr> {
    let mut all = super::groups(expr)?;
    all.extend(outer_to_inner(expr, outer)?);
    contraction(&expr.context(), &expr.args()[0], all)
}

/// `ArrayContraction._ArrayContraction_denest_PermuteDims`.
fn denest_permute(expr: &Expr, groups: &[Vec<usize>]) -> Result<Expr> {
    let ctx = expr.context();
    let p = perm::af_of(&expr.args()[1])?;
    let new_groups: Vec<Vec<usize>> = groups
        .iter()
        .map(|g| g.iter().map(|&j| p[j]).collect())
        .collect();
    let plist: Vec<usize> = p
        .iter()
        .copied()
        .filter(|i| !new_groups.iter().any(|g| g.contains(i)))
        .collect();
    let up: Vec<usize> = contraction_push_up(&new_groups, &plist)
        .into_iter()
        .map(|x| x.ok_or_else(|| Error::Type("None in permutation".into())))
        .collect::<Result<_>>()?;
    let q = perm::from_array(&up.iter().map(|&x| x as i64).collect::<Vec<_>>())?;
    let c = contraction(&ctx, &expr.args()[0], new_groups)?;
    super::permute::permute_dims(&ctx, &c, &q)
}

/// `ArrayContraction._ArrayContraction_denest_ArrayDiagonal`: diagonal
/// axes that are contracted join the contraction.
fn denest_diagonal(expr: &Expr, groups: &[Vec<usize>]) -> Result<Expr> {
    let ctx = expr.context();
    let mut diags: Vec<Option<Vec<usize>>> = super::groups(expr)?.into_iter().map(Some).collect();
    let dgroups: Vec<Vec<usize>> = diags.iter().flatten().cloned().collect();
    let r = rank(&expr.args()[0])?;
    let mut new_groups: Vec<Vec<usize>> = vec![];
    for g in groups {
        let mut grp: Vec<usize> = vec![];
        for p in diagonal_push_down(&dgroups, g, r) {
            match p {
                Some(Pos::Axis(a)) => grp.push(a),
                Some(Pos::Group(v)) => grp.extend(v),
                None => {
                    return Err(Error::Type(
                        "'<' not supported between instances of 'NoneType' and 'int'".into(),
                    ));
                }
            }
        }
        let mut ind = grp.clone();
        for d in diags.iter_mut() {
            let Some(dg) = d else { continue };
            if grp.iter().any(|i| dg.contains(i)) {
                ind.extend(dg.iter().copied());
                *d = None;
            }
        }
        ind.sort_unstable();
        ind.dedup();
        new_groups.push(ind);
    }
    let rest: Vec<Vec<usize>> = diags.into_iter().flatten().collect();
    let new_diags: Vec<Vec<usize>> = rest
        .iter()
        .map(|g| {
            contraction_push_up(&new_groups, g)
                .into_iter()
                .flatten()
                .collect()
        })
        .collect();
    let c = contraction(&ctx, &expr.args()[0], new_groups)?;
    super::diagonal::diagonal(&ctx, &c, new_diags, false)
}

/// `ArrayContraction._sort_fully_contracted_args`: the arguments contracted
/// on all their axes go first, sorted.
fn sort_fully_contracted_args(
    expr: &Expr,
    groups: Vec<Vec<usize>>,
) -> Result<(Expr, Vec<Vec<usize>>)> {
    if get_shape(expr)?.is_none() {
        return Ok((expr.clone(), groups));
    }
    let ctx = expr.context();
    let args = expr.args();
    let cumul = cumulative(&ucodegen_subranks(expr)?);
    let flat: Vec<usize> = groups.iter().flatten().copied().collect();
    let full: Vec<bool> = (0..args.len())
        .map(|i| (cumul[i]..cumul[i + 1]).all(|j| flat.contains(&j)))
        .collect();
    let mut pos: Vec<usize> = (0..args.len()).collect();
    pos.sort_by(|&x, &y| match (full[x], full[y]) {
        (true, true) => crate::order::sort_key(&args[x]).cmp(&crate::order::sort_key(&args[y])),
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        (false, false) => std::cmp::Ordering::Equal,
    });
    let new_args: Vec<Expr> = pos.iter().map(|&i| args[i].clone()).collect();
    let blocks: Vec<usize> = pos.iter().flat_map(|&i| cumul[i]..cumul[i + 1]).collect();
    let inv = invert(&blocks);
    let new_groups: Vec<Vec<usize>> = groups
        .iter()
        .map(|g| g.iter().map(|&j| inv[j]).collect())
        .collect();
    let tp = super::product::tensor_product(&ctx, new_args)?;
    Ok((tp, sort_contraction_indices(&new_groups)))
}

/// `ArrayContraction._lower_contraction_to_addends`: contractions within
/// one sum among the factors move into it.
fn lower_contraction_to_addends(
    expr: &Expr,
    groups: Vec<Vec<usize>>,
) -> Result<(Expr, Vec<Vec<usize>>)> {
    if is(expr, A::ArrayAdd) {
        return Err(Error::NotImplemented(String::new()));
    }
    if !is(expr, A::ArrayTensorProduct) {
        return Ok((expr.clone(), groups));
    }
    let ctx = expr.context();
    let args = expr.args();
    let cum = cumulative(&ucodegen_subranks(expr)?);
    let mut remaining: Vec<Vec<usize>> = vec![];
    let mut per_arg: Vec<Vec<Vec<usize>>> = vec![vec![]; args.len()];
    let mut backshift: Vec<usize> = vec![];
    for g in &groups {
        let mut found = false;
        for j in 0..args.len() {
            if !is(&args[j], A::ArrayAdd) {
                continue;
            }
            if g.iter().all(|&k| cum[j] <= k && k < cum[j + 1]) {
                per_arg[j].push(g.iter().map(|k| k - cum[j]).collect());
                backshift.extend(g.iter().copied());
                found = true;
                break;
            }
        }
        if !found {
            remaining.push(g.clone());
        }
    }
    if remaining.len() == groups.len() {
        return Ok((expr.clone(), groups));
    }
    let total = rank(expr)?;
    let mut shifts = Vec::with_capacity(total);
    let mut acc = 0;
    for i in 0..total {
        if backshift.contains(&i) {
            acc += 1;
        }
        shifts.push(acc);
    }
    let remaining: Vec<Vec<usize>> = remaining
        .iter()
        .map(|g| g.iter().map(|&j| j - shifts[j]).collect())
        .collect();
    let new_args = args
        .iter()
        .zip(per_arg)
        .map(|(a, c)| contraction(&ctx, a, c))
        .collect::<Result<Vec<_>>>()?;
    Ok((super::product::tensor_product(&ctx, new_args)?, remaining))
}

/// `ArrayContraction._get_contraction_tuples()`.
pub fn contraction_tuples(e: &Expr) -> Result<Vec<Vec<(usize, usize)>>> {
    let mapping = mapping_from_subranks(&super::shape::usubranks(&e.args()[0])?);
    super::groups(e)?
        .iter()
        .map(|g| {
            g.iter()
                .map(|&j| {
                    mapping
                        .get(j)
                        .copied()
                        .ok_or_else(|| Error::Key(j.to_string()))
                })
                .collect()
        })
        .collect()
}

/// `ArrayContraction._contraction_tuples_to_contraction_indices(expr,
/// contraction_tuples)`.
pub fn tuples_to_indices(expr: &Expr, tuples: &[Vec<(usize, usize)>]) -> Result<Vec<Vec<usize>>> {
    let cum = cumulative(&ucodegen_subranks(expr)?);
    Ok(tuples
        .iter()
        .map(|t| t.iter().map(|&(j, k)| cum[j] + k).collect())
        .collect())
}

/// `ArrayContraction.free_indices_to_position`.
pub fn free_indices_to_position(e: &Expr) -> Result<Vec<usize>> {
    let total: usize = super::shape::usubranks(&e.args()[0])?.iter().sum();
    let groups = super::groups(e)?;
    Ok((0..total)
        .filter(|i| !groups.iter().any(|g| g.contains(i)))
        .collect())
}

/// `ArrayContraction.sort_args_by_name()`.
pub fn sort_args_by_name(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let expr = &e.args()[0];
    if !is(expr, A::ArrayTensorProduct) {
        return Ok(e.clone());
    }
    let args = expr.args();
    let mut pos: Vec<usize> = (0..args.len()).collect();
    pos.sort_by_cached_key(|&i| crate::order::sort_key(&args[i]));
    let sorted: Vec<Expr> = pos.iter().map(|&i| args[i].clone()).collect();
    let reorder: Vec<usize> = (0..args.len())
        .map(|i| pos.iter().position(|&p| p == i).unwrap())
        .collect();
    let tuples: Vec<Vec<(usize, usize)>> = contraction_tuples(e)?
        .into_iter()
        .map(|t| t.into_iter().map(|(j, k)| (reorder[j], k)).collect())
        .collect();
    let tp = super::product::tensor_product(&ctx, sorted)?;
    let groups = tuples_to_indices(&tp, &tuples)?;
    contraction(&ctx, &tp, groups)
}

/// `ArrayContraction.flatten_contraction_of_diagonal()`.
pub fn flatten_contraction_of_diagonal(e: &Expr) -> Result<Expr> {
    if !is(&e.args()[0], A::ArrayDiagonal) {
        return Ok(e.clone());
    }
    let ctx = e.context();
    let diagonal = &e.args()[0];
    let underlying = &diagonal.args()[0];
    let underlying_rank = rank(underlying)?;
    let original_diags = super::groups(diagonal)?;
    let mut diags = original_diags.clone();
    let mut contractions = vec![];
    for group in super::groups(e)? {
        let mut down = vec![];
        for position in diagonal_push_down(&original_diags, &group, underlying_rank) {
            match position {
                Some(Pos::Axis(axis)) => down.push(axis),
                Some(Pos::Group(axes)) => down.extend(axes),
                None => return Err(Error::Index("list index out of range".into())),
            }
        }
        let mut merged = down.clone();
        diags.retain(|axes| {
            if axes.iter().any(|axis| down.contains(axis)) {
                merged.extend(axes);
                false
            } else {
                true
            }
        });
        merged.sort_unstable();
        merged.dedup();
        contractions.push(merged);
    }
    let lifted = contractions
        .iter()
        .map(|group| {
            diagonal_push_up(&diags, group, underlying_rank)
                .into_iter()
                .map(|axis| axis.ok_or_else(|| Error::Index("list index out of range".into())))
                .collect::<Result<Vec<_>>>()
        })
        .collect::<Result<Vec<_>>>()?;
    let remaining_diagonal = super::diagonal::diagonal(&ctx, underlying, diags, false)?;
    contraction(&ctx, &remaining_diagonal, lifted)
}

/// `ArrayContraction.split_multiple_contractions()`: contractions of more
/// than two axes rewritten as chains of pairwise ones where the extra
/// arguments are vectors (diagonalized).
pub fn split_multiple_contractions(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut editor = Editor::new(e)?;
    let groups = super::groups(e)?;
    let expr_shape = get_shape(&e.args()[0])?;
    let mut onearray_insert: Vec<usize> = vec![];
    for (indl, links) in groups.iter().enumerate() {
        if links.len() <= 2 {
            continue;
        }
        let positions = editor.get_mapping_for_index(indl as i64)?;
        let distinct_args: std::collections::HashSet<_> =
            positions.iter().map(|(arg, _)| arg).collect();
        if distinct_args.len() != positions.len() {
            // A trace-like repeated argument is not a matrix-chain link.
            continue;
        }
        let current_dimension = expr_shape
            .as_ref()
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?[links[0]]
            .clone();
        let mut not_vectors: Vec<(usize, usize)> = vec![];
        let mut vectors: Vec<(usize, usize)> = vec![];
        for (arg_ind, rel_ind) in positions {
            let id = editor.args_with_ind[arg_ind].id;
            let mat = editor.args_with_ind[arg_ind]
                .element
                .clone()
                .ok_or_else(|| {
                    Error::Attribute("'NoneType' object has no attribute 'shape'".into())
                })?;
            let mshape = super::shape::shape_of(&mat)?.unwrap_or_default();
            let (start, _) = editor.get_absolute_range(id)?;
            let other_abs = (start + 1) as i64 - rel_ind as i64;
            let not_vector = !mshape.iter().any(|s| s.is_one())
                || (current_dimension.is_one()
                    && !(mshape.len() == 2 && mshape.iter().all(|s| s.is_one())))
                || groups
                    .iter()
                    .enumerate()
                    .any(|(li, l)| li != indl && l.iter().any(|&x| x as i64 == other_abs));
            if not_vector {
                not_vectors.push((id, rel_ind));
            } else {
                vectors.push((id, rel_ind));
            }
        }
        if not_vectors.len() > 2 {
            continue;
        }
        let mut chain: Vec<(usize, usize)> = not_vectors.iter().take(1).copied().collect();
        chain.extend(vectors.iter().copied());
        chain.extend(not_vectors.iter().skip(1).copied());
        let (first, rel) = chain[0];
        let fi = editor.index_of(first)?;
        let mut new_index = editor.args_with_ind[fi].indices[rel];
        let middle = if chain.len() > 2 {
            &chain[1..chain.len() - 1]
        } else {
            &[][..]
        };
        // Only interior vectors get diagonalized: boundary vectors retain
        // their free size-one axis (master #30132).
        for &(id, _) in middle {
            let i = editor.index_of(id)?;
            let v = editor.args_with_ind[i].element.clone().unwrap();
            let d = bela_matrices::expressions::diagonal::diag_matrix(&ctx, &v)?;
            editor.args_with_ind[i].element =
                Some(bela_matrices::expressions::diagonal::doit(&d)?);
        }
        for &(id, rel) in middle {
            let i = editor.index_of(id)?;
            editor.args_with_ind[i].indices[rel] = new_index;
            new_index = Some(editor.get_new_contraction_index());
            let none = editor.args_with_ind[i]
                .indices
                .iter()
                .position(Option::is_none)
                .ok_or_else(|| value_error("None is not in list"))?;
            if none != 1 - rel {
                return Err(Error::InvalidArgument("AssertionError".into()));
            }
            editor.args_with_ind[i].indices[none] = new_index;
            onearray_insert.push(id);
        }
        let (last, rel) = chain[chain.len() - 1];
        let li = editor.index_of(last)?;
        editor.args_with_ind[li].indices[rel] = new_index;
    }
    for id in onearray_insert {
        let one = super::elements::one_array(&ctx, vec![ctx.one()])?;
        let arg = ArgE::with_indices(&mut editor, one, vec![None]);
        editor.insert_after(id, arg)?;
    }
    editor.to_array_contraction()
}

/// `get_rank` of the contraction's expression, for the bindings.
pub fn expr_rank(e: &Expr) -> Result<i64> {
    get_rank(&e.args()[0])
}
