//! The recognition of matrix products, traces and Hadamard products in an
//! edited contraction (`_support_function_tp1_recognize`,
//! `identify_hadamard_products`), and the identity matrices that can be
//! dropped from a contraction.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;

use std::collections::HashMap;

use super::super::editor::{ArgE, Editor, Ind, py_invert};
use super::super::shape::{get_rank, shape_of};
use super::super::utils::{cumulative, diagonal_push_up, mapping_from_subranks};
use super::super::{
    ArrClass as A, contraction, diagonal, elements, is, is_matrix_expr, permute, product,
};
use super::{a2m_tensor_product, is_identity_class, transpose_node};
use crate::error::{Error, Result};
use crate::expr::Expr;
use bela_matrices::expressions as mx;

/// `Trace(x)._normalize()`.
fn normalized_trace(x: &Expr) -> Result<Expr> {
    let t = mx::trace::new(&x.context(), x)?;
    mx::trace::normalize(&t)
}

/// `_get_candidate_for_matmul_from_contraction(scan_indices,
/// remaining_args)`: an argument to multiply with, whether it is
/// transposed, and the index they share.
fn candidate_for_matmul(editor: &Editor, scan: &[Ind], from: usize) -> (Option<usize>, bool, i64) {
    let scan: Vec<i64> = scan.iter().flatten().copied().collect();
    if scan.is_empty() {
        return (None, false, -1);
    }
    let mut transpose = false;
    let mut candidate: Option<usize> = None;
    let mut cindex = -1;
    for arg in &editor.args_with_ind[from..] {
        if !arg.element.as_ref().is_some_and(is_matrix_expr) {
            continue;
        }
        for &index in &scan {
            if cindex != -1 && cindex != index {
                continue;
            }
            if arg.indices.contains(&Some(index)) {
                if arg.indices.iter().all(|i| *i == Some(index)) {
                    candidate = None;
                    break;
                }
                if candidate.is_none() {
                    candidate = Some(arg.id);
                    cindex = index;
                    transpose = arg.indices.get(1) == Some(&Some(index));
                } else {
                    candidate = None;
                    break;
                }
            }
        }
    }
    (candidate, transpose, cindex)
}

/// `_insert_candidate_into_editor`: the product of the argument and the
/// candidate (removed from the editor), and the candidate's other index.
fn insert_candidate(
    editor: &mut Editor,
    arg: usize,
    candidate: usize,
    transpose1: bool,
    transpose2: bool,
) -> Result<(ArgE, Ind)> {
    let cand = editor.arg(candidate)?.clone();
    let mut other = cand.element.clone().unwrap();
    let other_index = if transpose2 {
        other = transpose_node(&other);
        cand.indices[0]
    } else {
        cand.indices[1]
    };
    let mine = editor.arg(arg)?.element.clone().unwrap();
    let left = if transpose1 {
        transpose_node(&mine)
    } else {
        mine
    };
    let new_element = super::super::times(&left, &other)?;
    let pos = editor.index_of(candidate)?;
    editor.args_with_ind.remove(pos);
    let new = ArgE::new(editor, new_element)?;
    Ok((new, other_index))
}

/// Axis slots carrying an index, including repetitions within one argument.
fn count_index_slots(editor: &Editor, index: Ind) -> usize {
    editor
        .args_with_ind
        .iter()
        .map(|arg| arg.indices.iter().filter(|&&slot| slot == index).count())
        .sum()
}

/// `_support_function_tp1_recognize(contraction_indices, args)`.
pub fn support_function_tp1_recognize(groups: &[Vec<usize>], args: Vec<Expr>) -> Result<Expr> {
    let Some(first) = args.first() else {
        return Err(Error::Index("list index out of range".into()));
    };
    let ctx = first.context();
    if groups.is_empty() {
        return a2m_tensor_product(&ctx, args);
    }
    let tp = product::tensor_product(&ctx, args)?;
    let ac = contraction::contraction(&ctx, &tp, groups.to_vec())?;
    let mut editor = Editor::new(&ac)?;
    editor.track_permutation_start();
    loop {
        let mut stop = true;
        let mut i = 0;
        while i < editor.args_with_ind.len() {
            let arg = editor.args_with_ind[i].clone();
            if !arg.element.as_ref().is_some_and(is_matrix_expr) {
                i += 1;
                continue;
            }
            let first_index = arg.indices[0];
            let second_index = arg.indices[1];
            let f1 = editor.count_args_with_index(first_index);
            let f2 = editor.count_args_with_index(second_index);
            if first_index.is_some() && f1 == 1 && first_index == second_index {
                stop = false;
                let t = normalized_trace(arg.element.as_ref().unwrap())?;
                editor.args_with_ind[i].element = Some(t);
                editor.args_with_ind[i].indices = vec![];
                break;
            }
            let mut scan = vec![];
            if f1 == 2 && count_index_slots(&editor, first_index) == 2 {
                scan.push(first_index);
            }
            if f2 == 2 && count_index_slots(&editor, second_index) == 2 {
                scan.push(second_index);
            }
            let (cand, transpose, found) = candidate_for_matmul(&editor, &scan, i + 1);
            if let Some(cand) = cand {
                stop = false;
                editor.track_permutation_merge(arg.id, cand)?;
                let transpose1 = Some(found) == first_index;
                let (mut new, other_index) =
                    insert_candidate(&mut editor, arg.id, cand, transpose1, transpose)?;
                new.indices = if Some(found) == first_index {
                    vec![second_index, other_index]
                } else {
                    vec![first_index, other_index]
                };
                if new.indices[0] == new.indices[1] && new.indices[0].is_some() {
                    let index = new.indices[0];
                    let remaining_slots: usize = editor
                        .args_with_ind
                        .iter()
                        .filter(|other| other.id != arg.id)
                        .map(|other| other.indices.iter().filter(|&&slot| slot == index).count())
                        .sum();
                    // A shared diagonal index is a trace only after its
                    // final occurrence outside this merged argument is gone.
                    if remaining_slots == 0 {
                        new.element = Some(normalized_trace(new.element.as_ref().unwrap())?);
                        new.indices = vec![];
                    }
                }
                editor.args_with_ind[i] = new;
                break;
            }
            i += 1;
        }
        if stop {
            break;
        }
    }
    editor.refresh_indices();
    super::absorb_scalars(&editor.to_array_contraction()?)
}

/// `check_transpose(x)` of `identify_hadamard_products`.
fn in_order(x: &[Ind]) -> bool {
    let v: Vec<i64> = x
        .iter()
        .map(|i| {
            let i = i.unwrap_or(0);
            if i >= 0 { i } else { -1 - i }
        })
        .collect();
    let mut s = v.clone();
    s.sort_unstable();
    v == s
}

/// `identify_hadamard_products(expr)`: arguments sharing both their
/// (contracted or diagonal) indices make a Hadamard product, or a trace.
pub fn identify_hadamard_products(expr: &Expr) -> Result<Expr> {
    if ![A::ArrayContraction, A::ArrayDiagonal, A::ArrayTensorProduct]
        .iter()
        .any(|&class| is(expr, class))
    {
        return Ok(expr.clone());
    }
    let ctx = expr.context();
    let mut editor = Editor::new(expr)?;
    let mut map_contr: Vec<(Vec<i64>, Vec<usize>)> = vec![];
    let mut map_ind: HashMap<Ind, usize> = HashMap::new();
    for a in &editor.args_with_ind {
        for i in &a.indices {
            *map_ind.entry(*i).or_default() += 1;
        }
        if a.indices.contains(&None) {
            continue;
        }
        let mut key: Vec<i64> = a.indices.iter().flatten().copied().collect();
        key.sort_unstable();
        key.dedup();
        match map_contr.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(a.id),
            None => map_contr.push((key, vec![a.id])),
        }
    }
    let keys: Vec<Vec<i64>> = map_contr.iter().map(|(k, _)| k.clone()).collect();
    for (k, v) in &map_contr {
        let mut make_trace = false;
        let mut first_element = ctx.one();
        if k.len() == 1 && k[0] < 0 {
            let index = Some(k[0]);
            let identities: Vec<usize> = editor
                .args_with_ind
                .iter()
                .filter(|arg| {
                    arg.element.as_ref().is_some_and(is_identity_class)
                        && arg.indices.iter().filter(|&&slot| slot == index).count() == 1
                        && arg.indices.contains(&None)
                })
                .map(|arg| arg.id)
                .collect();
            if identities.len() == 1 && map_ind.get(&index).copied().unwrap_or(0) == 2 * v.len() + 1
            {
                let identity = editor.arg(identities[0])?.element.clone().unwrap();
                let identity_shape = shape_of(&identity)?;
                let mut factors = v
                    .iter()
                    .map(|id| Ok(editor.arg(*id)?.element.clone().unwrap()))
                    .collect::<Result<Vec<_>>>()?;
                let mut compatible = true;
                for factor in &factors {
                    if !is_matrix_expr(factor) || shape_of(factor)? != identity_shape {
                        compatible = false;
                        break;
                    }
                }
                if compatible {
                    factors.push(identity);
                    let hp = mx::hadamard::hadamard_product(&ctx, factors)?;
                    editor.arg_mut(identities[0])?.element = Some(hp);
                    for id in v {
                        let pos = editor.index_of(*id)?;
                        editor.args_with_ind.remove(pos);
                    }
                }
            }
            continue;
        }
        if k.len() == 1 && k[0] >= 0 && keys.iter().filter(|kk| kk.contains(&k[0])).count() == 1 {
            if map_ind.get(&Some(k[0])).copied().unwrap_or(0) != 2 * v.len() {
                // Other arguments still carry this diagonal index: retain
                // its contraction rather than consuming it as a trace.
                let factors = v
                    .iter()
                    .map(|id| Ok(editor.arg(*id)?.element.clone()))
                    .collect::<Result<Vec<_>>>()?;
                if v.len() > 1
                    && factors
                        .iter()
                        .all(|factor| factor.as_ref().is_some_and(is_matrix_expr))
                {
                    let hp = mx::hadamard::hadamard_product(
                        &ctx,
                        factors.into_iter().flatten().collect(),
                    )?;
                    let arg = ArgE::with_indices(&mut editor, hp, vec![Some(k[0]), Some(k[0])]);
                    editor.insert_after(v[0], arg)?;
                    for id in v {
                        let pos = editor.index_of(*id)?;
                        editor.args_with_ind.remove(pos);
                    }
                }
                continue;
            }
            make_trace = true;
        } else if k.len() != 2 {
            continue;
        }
        if v.len() == 1 {
            continue;
        }
        let count = |j: i64| *map_ind.get(&Some(j)).unwrap_or(&0);
        let factors: Vec<usize> = if k.iter().all(|&j| count(j) == v.len() && j >= 0) {
            make_trace = true;
            let a0 = editor.arg(v[0])?;
            first_element = a0.element.clone().unwrap();
            if !in_order(&a0.indices) {
                first_element = mx::doit::transpose(&first_element)?;
            }
            v[1..].to_vec()
        } else {
            v.clone()
        };
        let mut hfactors = vec![];
        for id in &factors {
            let a = editor.arg(*id)?;
            let el = a.element.clone().unwrap();
            hfactors.push(if in_order(&a.indices) {
                el
            } else {
                transpose_node(&el)
            });
        }
        let mut hp = mx::hadamard::hadamard_product(&ctx, hfactors)?;
        let mut hp_indices = editor.arg(v[0])?.indices.clone();
        if !in_order(&editor.arg(factors[0])?.indices) {
            hp_indices.reverse();
        }
        if make_trace {
            let t = mx::doit::transpose(&hp)?;
            hp = normalized_trace(&super::super::times(&first_element, &t)?)?;
            hp_indices = vec![];
        }
        let new = ArgE::with_indices(&mut editor, hp, hp_indices);
        editor.insert_after(v[0], new)?;
        for id in v {
            let pos = editor.index_of(*id)?;
            editor.args_with_ind.remove(pos);
        }
    }
    editor.to_array_contraction()
}

/// `identify_removable_identity_matrices(expr)`.
pub fn identify_removable_identity_matrices(expr: &Expr) -> Result<Expr> {
    let mut editor = Editor::new(expr)?;
    let mut flag = true;
    while flag {
        flag = false;
        for idx in 0..editor.args_with_ind.len() {
            let arg = editor.args_with_ind[idx].clone();
            let Some(el) = arg.element.clone() else {
                continue;
            };
            if is_identity_class(&el) {
                if arg.indices == [None, None] {
                    continue;
                } else if arg.indices.contains(&None) {
                    let ind = *arg.indices.iter().flatten().next().unwrap();
                    let counted = editor.count_args_with_index(Some(ind));
                    if counted == 1 {
                        let shape = shape_of(&el)?.unwrap();
                        let ones = elements::one_array(&expr.context(), vec![shape[0].clone()])?;
                        let replacement = ArgE::new(&mut editor, ones)?;
                        editor.insert_after(arg.id, replacement)?;
                        let pos = editor.index_of(arg.id)?;
                        editor.args_with_ind.remove(pos);
                        flag = true;
                        break;
                    }
                } else if arg.indices.len() == 2 && arg.indices[0] == arg.indices[1] {
                    let counted = editor.count_args_with_index(arg.indices[0]);
                    if counted > 1 {
                        editor.args_with_ind.remove(idx);
                        flag = true;
                        break;
                    }
                }
            } else if is_diagonal(&el)? {
                if arg.indices == [None, None] || arg.indices.contains(&None) {
                    continue;
                }
                if arg.indices.len() == 2 && arg.indices[0] == arg.indices[1] {
                    let ind = arg.indices[0];
                    if editor.count_args_with_index(ind) == 3 {
                        let new = editor.get_new_contraction_index();
                        let others: Vec<usize> = editor
                            .args_with_ind
                            .iter()
                            .filter(|a| a.id != arg.id)
                            .map(|a| a.id)
                            .collect();
                        let o = editor.arg_mut(others[1])?;
                        o.indices = o
                            .indices
                            .iter()
                            .map(|j| if *j == ind { Some(new) } else { *j })
                            .collect();
                        editor.args_with_ind[idx].indices = vec![ind, Some(new)];
                        flag = true;
                        break;
                    }
                }
            }
        }
    }
    editor.to_array_contraction()
}

/// `ask(Q.diagonal(e))`.
fn is_diagonal(e: &Expr) -> Result<bool> {
    let ctx = e.context();
    let q = ctx.q(crate::predicate::Pred::Diagonal, std::slice::from_ref(e));
    Ok(ctx.ask(&q, &ctx.boolean(true), &[], &[])? == Some(true))
}

/// `remove_identity_matrices(expr)`: identity matrices contracted with a
/// single other argument dropped; the removed axes.
pub fn remove_identity_matrices(expr: &Expr) -> Result<(Expr, Vec<usize>)> {
    let ctx = expr.context();
    let mut editor = Editor::new(expr)?;
    let mut removed: Vec<usize> = vec![];
    let free = cumulative(
        &editor
            .args_with_ind
            .iter()
            .map(|a| a.indices.iter().filter(|i| i.is_none()).count())
            .collect::<Vec<_>>(),
    );
    let free_map: HashMap<usize, usize> = editor
        .args_with_ind
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id, free[i]))
        .collect();
    struct FreedIdentityAxis {
        target: usize,
        index: i64,
        argument: usize,
        old_indices: Vec<Ind>,
    }
    let mut update_pairs = vec![];
    for ind in 0..editor.number_of_contraction_indices {
        let args = editor.get_args_with_index(Some(ind));
        let is_id = |id: &usize| {
            editor
                .arg(*id)
                .ok()
                .and_then(|a| a.element.as_ref())
                .is_some_and(is_identity_class)
        };
        let ids: Vec<usize> = args.iter().filter(|a| is_id(a)).copied().collect();
        if ids.len() + 1 != args.len() || ids.is_empty() {
            continue;
        }
        let non_identity = *args.iter().find(|a| !is_id(a)).unwrap();
        if ids
            .iter()
            .any(|id| !editor.arg(*id).unwrap().indices.contains(&None))
        {
            continue;
        }
        // Two slots on the same non-identity matrix form diagonal
        // extraction, not an axis that can be freed by dropping identities.
        if editor
            .arg(non_identity)?
            .indices
            .iter()
            .filter(|&&i| i == Some(ind))
            .count()
            != 1
        {
            continue;
        }
        for id in &ids {
            let a = editor.arg_mut(*id)?;
            a.element = None;
            let n = a.indices.iter().filter(|i| i.is_none()).count();
            removed.extend(free_map[id]..free_map[id] + n);
        }
        let last = removed
            .pop()
            .ok_or_else(|| Error::Index("pop from empty list".into()))?;
        let ni = editor.arg_mut(non_identity)?;
        update_pairs.push(FreedIdentityAxis {
            target: last,
            index: ind,
            argument: non_identity,
            old_indices: ni.indices.clone(),
        });
        ni.indices = ni
            .indices
            .iter()
            .map(|i| if *i == Some(ind) { None } else { *i })
            .collect();
    }
    removed.sort_unstable();
    let rank = super::super::shape::rank(expr)?;
    let mut shifts = Vec::with_capacity(rank);
    let mut acc = 0;
    for i in 0..rank {
        if removed.contains(&i) {
            acc += 1;
        }
        shifts.push(acc);
    }
    let mut perm_map: Vec<(usize, usize)> = vec![];
    for FreedIdentityAxis {
        target: last,
        index: ind,
        argument: non_identity,
        old_indices: inds,
    } in &update_pairs
    {
        let freed: Vec<usize> = inds
            .iter()
            .enumerate()
            .filter(|(_, e)| **e == Some(*ind))
            .map(|(i, _)| i)
            .collect();
        if freed.len() != 1 {
            return Err(Error::InvalidArgument("AssertionError".into()));
        }
        // Find this pair's freed axis among CURRENT surviving free axes,
        // not the original layout or a different pair's matrix offset.
        let mut j = 0;
        for arg in &editor.args_with_ind {
            if arg.element.is_none() {
                continue;
            }
            if arg.id == *non_identity {
                j += arg.indices[..freed[0]]
                    .iter()
                    .filter(|i| i.is_none())
                    .count();
                break;
            }
            j += arg.indices.iter().filter(|i| i.is_none()).count();
        }
        match perm_map.iter_mut().find(|(k, _)| *k == j) {
            Some((_, v)) => *v = *last,
            None => perm_map.push((j, *last)),
        }
    }
    editor.args_with_ind.retain(|a| a.element.is_some());
    let ret = editor.to_array_contraction()?;
    let mut permutation: Vec<i64> = vec![];
    let (mut counter, mut counter2) = (0usize, 0usize);
    for j in 0..rank {
        if removed.contains(&j) {
            continue;
        }
        if let Some((_, target)) = perm_map.iter().find(|(k, _)| *k == counter2) {
            permutation.push(*target as i64 - shifts[*target] as i64);
            counter2 += 1;
        } else {
            while perm_map.iter().any(|(_, v)| *v == counter) {
                counter += 1;
            }
            permutation.push(counter as i64);
            counter += 1;
            counter2 += 1;
        }
    }
    let p = py_invert(&permutation)?;
    Ok((permute::permute_dims(&ctx, &ret, &p)?, removed))
}

/// `_array_diag2contr_diagmatrix(expr)`: diagonals of a vector with a
/// matrix rewritten as contractions with `DiagMatrix`.
pub fn array_diag2contr_diagmatrix(expr: &Expr) -> Result<Expr> {
    let ctx = expr.context();
    let inner = &expr.args()[0];
    if !is(inner, A::ArrayTensorProduct) {
        return Ok(expr.clone());
    }
    let mut args: Vec<Expr> = inner.args().to_vec();
    let mut diags: Vec<Option<Vec<usize>>> =
        super::super::groups(expr)?.into_iter().map(Some).collect();
    let subranks = args
        .iter()
        .map(super::super::shape::usubrank)
        .collect::<Result<Vec<_>>>()?;
    let mapping = mapping_from_subranks(&subranks);
    let links: Vec<Vec<(usize, usize)>> = diags
        .iter()
        .map(|d| d.as_ref().unwrap().iter().map(|&j| mapping[j]).collect())
        .collect();
    let mut contr: Vec<((usize, usize), (usize, usize))> = vec![];
    let mut replaced = vec![false; args.len()];
    let mut converted = vec![false; diags.len()];
    let mut partner_used = vec![false; args.len()];
    for i in 0..diags.len() {
        if diags[i].as_ref().is_none_or(|d| d.len() != 2) {
            continue;
        }
        let ((o1, i1), (o2, i2)) = (links[i][0], links[i][1]);
        let (a1, a2) = (args[o1].clone(), args[o2].clone());
        if get_rank(&a1)? != 2 || get_rank(&a2)? != 2 {
            // Replaced vectors have a surviving size-one axis. Its
            // diagonal group still matters and will be remapped below.
            continue;
        }
        let s1 = shape_of(&a1)?.unwrap_or_default();
        let s2 = shape_of(&a2)?.unwrap_or_default();
        let (j1, j2) = (1 - i1, 1 - i2);
        if s1[j1].is_one() && !partner_used[o1] {
            let d = if !s1[i1].is_one() {
                mx::diagonal::diag_matrix(&ctx, &a1)?
            } else {
                a1.clone()
            };
            args.push(d);
            contr.push(((o2, i2), (args.len() - 1, i1)));
            diags[i] = None;
            args[o1] = elements::one_array(&ctx, vec![s1[j1].clone()])?;
            replaced[o1] = true;
            converted[i] = true;
            partner_used[o2] = true;
        } else if s2[j2].is_one() && !partner_used[o2] {
            let d = if !s2[i2].is_one() {
                mx::diagonal::diag_matrix(&ctx, &a2)?
            } else {
                a2.clone()
            };
            args.push(d);
            contr.push(((o1, i1), (args.len() - 1, i2)));
            diags[i] = None;
            args[o2] = elements::one_array(&ctx, vec![s2[j2].clone()])?;
            replaced[o2] = true;
            converted[i] = true;
            partner_used[o1] = true;
        }
    }
    if !converted.iter().any(|&value| value) {
        return Ok(expr.clone());
    }
    let ranks = args
        .iter()
        .map(super::super::shape::rank)
        .collect::<Result<Vec<_>>>()?;
    let cum = cumulative(&ranks);
    let groups: Vec<Vec<usize>> = contr
        .iter()
        .map(|((a, b), (c, d))| vec![cum[*a] + b, cum[*c] + d])
        .collect();
    let contracted_axes: Vec<usize> = groups.iter().flatten().copied().collect();
    let mut new_diags = vec![];
    for (group, link) in diags.iter().zip(&links) {
        let Some(group) = group else { continue };
        if group.len() != 2 && link.iter().any(|&(outer, _)| replaced[outer]) {
            // A larger group cannot be rewritten through a rank-changing
            // vector replacement; preserve the original exact expression.
            return Ok(expr.clone());
        }
        let mapped = link
            .iter()
            .map(|&(outer, inner)| {
                let position = cum[outer] + if replaced[outer] { 0 } else { inner };
                position
                    - contracted_axes
                        .iter()
                        .filter(|&&axis| axis < position)
                        .count()
            })
            .collect();
        new_diags.push(mapped);
    }
    let tp = product::tensor_product(&ctx, args)?;
    let tc = contraction::contraction(&ctx, &tp, groups)?;
    let td = diagonal::diagonal(&ctx, &tc, new_diags, false)?;
    // Converted diagonal outputs precede surviving ones in the rewrite.
    // Restore their original interleaving after the ordinary free axes.
    let n_free = super::super::shape::rank(expr)? - diags.len();
    let n_converted = converted.iter().filter(|&&value| value).count();
    let mut permutation: Vec<usize> = (0..n_free + diags.len()).collect();
    let (mut conv_rank, mut surv_rank) = (0, 0);
    for (i, &was_converted) in converted.iter().enumerate() {
        let position = if was_converted {
            let position = n_free + conv_rank;
            conv_rank += 1;
            position
        } else {
            let position = n_free + n_converted + surv_rank;
            surv_rank += 1;
            position
        };
        permutation[position] = n_free + i;
    }
    permute::permute_dims(&ctx, &td, &permutation)
}

/// `_remove_diagonalized_identity_matrices(expr)`: identity matrices on a
/// diagonal with a vector replaced by the vector's `DiagMatrix`.
pub fn remove_diagonalized_identity_matrices(expr: &Expr) -> Result<(Expr, Vec<usize>)> {
    let mut editor = Editor::new(expr)?;
    let ndiag = editor.number_of_diagonal_indices() as i64;
    let mut removed: Vec<usize> = vec![];
    for i in 0..editor.args_with_ind.len() {
        let arg = editor.args_with_ind[i].clone();
        if !arg.element.as_ref().is_some_and(is_identity_class) {
            continue;
        }
        if !(arg.indices.contains(&None) && arg.indices.iter().any(|j| j.is_some_and(|j| j < 0))) {
            continue;
        }
        let diag_ind = *arg.indices.iter().flatten().next().unwrap();
        if diag_ind >= 0 || diag_ind < -ndiag {
            return Err(Error::Key(diag_ind.to_string()));
        }
        let Some(other) = editor
            .args_with_ind
            .iter()
            .find(|a| a.id != arg.id && a.indices.contains(&Some(diag_ind)))
            .map(|a| a.id)
        else {
            return Err(Error::Index("list index out of range".into()));
        };
        let o = editor.arg(other)?.clone();
        let Some(oel) = o.element.clone() else {
            continue;
        };
        if !is_matrix_expr(&oel) {
            continue;
        }
        if !shape_of(&oel)?.unwrap_or_default().iter().any(Expr::is_one) {
            continue;
        }
        if !o.indices.contains(&None) {
            continue;
        }
        editor.args_with_ind[i].element = None;
        let none_index = o.indices.iter().position(Option::is_none).unwrap();
        let d = mx::diagonal::diag_matrix(&oel.context(), &oel)?;
        editor.arg_mut(other)?.element = Some(d);
        let (start, _) = editor.get_absolute_range(other)?;
        removed.push(start + none_index);
    }
    editor.args_with_ind.retain(|a| a.element.is_some());
    let groups = super::super::groups(expr)?;
    let r = super::super::shape::rank(&expr.args()[0])?;
    let up: Vec<usize> = diagonal_push_up(&groups, &removed, r)
        .into_iter()
        .map(|x| x.ok_or_else(|| Error::Type("None in removed axes".into())))
        .collect::<Result<_>>()?;
    Ok((editor.to_array_contraction()?, up))
}

/// `_array_contraction_to_diagonal_multiple_identity(expr)`: contractions
/// of several arguments through identity matrices as diagonals.
pub fn contraction_to_diagonal_multiple_identity(expr: &Expr) -> Result<(Expr, Vec<usize>)> {
    let mut editor = Editor::new(expr)?;
    editor.track_permutation_start();
    let removed: Vec<usize> = vec![];
    let mut diag_counter = 0i64;
    for i in 0..editor.number_of_contraction_indices {
        let mut identities = vec![];
        let mut args = vec![];
        for a in &editor.args_with_ind {
            if !a.indices.contains(&Some(i)) {
                continue;
            }
            if a.element.as_ref().is_some_and(is_identity_class) {
                identities.push(a.id);
            } else {
                args.push(a.id);
            }
        }
        if identities.is_empty() || args.len() + identities.len() < 3 {
            continue;
        }
        let new_diag = -1 - diag_counter;
        diag_counter += 1;
        let id1 = identities[0];
        if !editor.arg(id1)?.indices.contains(&None) {
            continue;
        }
        let (fs, _) = editor.get_absolute_free_range(id1)?;
        if let Some(track) = editor.track_permutation.as_mut()
            && let Some(Some(last)) = track.last_mut()
        {
            last.push(fs as i64);
        }
        editor.arg_mut(id1)?.element = None;
        // Only the first identity is replaced by the diagonal output.
        // Every additional identity duplicates that output along its free
        // axis and must survive as part of the diagonal embedding.
        for id in identities[1..].iter().chain(&args) {
            let a = editor.arg_mut(*id)?;
            a.indices = a
                .indices
                .iter()
                .map(|j| if *j == Some(i) { Some(new_diag) } else { *j })
                .collect();
        }
    }
    if let Some(track) = editor.track_permutation.as_mut() {
        for (j, a) in editor.args_with_ind.iter().enumerate() {
            if a.element.is_none() {
                track[j] = None;
            }
        }
        track.retain(Option::is_some);
        let mut all: Vec<i64> = track.iter().flatten().flatten().copied().collect();
        all.sort_unstable();
        all.dedup();
        for t in track.iter_mut().flatten() {
            for x in t.iter_mut() {
                *x = all.iter().position(|y| y == x).unwrap() as i64;
            }
        }
    }
    editor.args_with_ind.retain(|a| a.element.is_some());
    Ok((editor.to_array_contraction()?, removed))
}
