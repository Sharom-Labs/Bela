//! `convert_indexed_to_array` (`from_indexed_to_array.py`): an
//! expression in indices (sums of products of `Indexed`, `MatrixElement`
//! and `ArrayElement` objects) as an array expression, with the order of
//! its free indices.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use super::shape::get_shape;
use super::{ArrClass as A, add, contraction, diagonal, elements, is, permute, product};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::indexed;
use bela_matrices::MatClass as M;
use bela_matrices::expressions as mx;

/// An index: an expression, or the frozenset of indices a `KroneckerDelta`
/// identifies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Index {
    One(Expr),
    /// The elements in a fixed order.
    Set(Vec<Expr>),
}

impl Index {
    fn set(mut v: Vec<Expr>) -> Index {
        v.sort_by_cached_key(crate::order::sort_key);
        v.dedup();
        Index::Set(v)
    }

    fn contains(&self, e: &Expr) -> bool {
        matches!(self, Index::Set(v) if v.contains(e))
    }

    fn is_int(&self) -> bool {
        matches!(self, Index::One(e) if matches!(e.as_number(), Some(crate::Number::Integer(_))))
    }

    /// `default_sort_key` order: expressions first, then the sets.
    fn cmp_key(&self, other: &Index) -> Ordering {
        match (self, other) {
            (Index::One(a), Index::One(b)) => {
                crate::order::sort_key(a).cmp(&crate::order::sort_key(b))
            }
            (Index::One(_), Index::Set(_)) => Ordering::Less,
            (Index::Set(_), Index::One(_)) => Ordering::Greater,
            (Index::Set(a), Index::Set(b)) => a.len().cmp(&b.len()).then_with(|| {
                let ka: Vec<_> = a.iter().map(crate::order::sort_key).collect();
                let kb: Vec<_> = b.iter().map(crate::order::sort_key).collect();
                ka.cmp(&kb)
            }),
        }
    }
}

/// `_get_diagonal_indices(flattened_indices)`: repeated indices as
/// diagonals, the free indices with the diagonal ones last.
fn diagonal_indices(flat: &[Index]) -> (Vec<Vec<usize>>, Vec<Index>) {
    let mut axes: Vec<(Index, Vec<usize>)> = vec![];
    for (i, ind) in flat.iter().enumerate() {
        if ind.is_int() {
            continue;
        }
        match axes.iter_mut().find(|(k, _)| k == ind) {
            Some((_, v)) => v.push(i),
            None => axes.push((ind.clone(), vec![i])),
        }
    }
    axes.retain(|(_, v)| v.len() > 1);
    let mut ret: Vec<Index> = flat
        .iter()
        .filter(|i| !axes.iter().any(|(k, _)| k == *i))
        .cloned()
        .collect();
    // Sorted by first appearance, which is already their order.
    let groups = axes.iter().map(|(_, v)| v.clone()).collect();
    ret.extend(axes.into_iter().map(|(k, _)| k));
    (groups, ret)
}

/// `_get_argindex(subindices, ind)`.
fn argindex(sub: &[Index], ind: &Expr) -> Result<usize> {
    for (i, s) in sub.iter().enumerate() {
        if *s == Index::One(ind.clone()) || s.contains(ind) {
            return Ok(i);
        }
    }
    Err(Error::Index(format!("{ind} not found in indices")))
}

/// `_convert_indexed_to_array(expr)`.
pub fn convert(e: &Expr) -> Result<(Expr, Vec<Index>)> {
    let ctx = e.context();
    if let Node::Compound(Compound::Sum, a) = e.node() {
        return convert_sum(e, a);
    }
    if let Node::Mul(_) = e.node() {
        let a = crate::order::sympy_args(e);
        let mut args = vec![];
        let mut indices = vec![];
        for x in a.iter() {
            let (y, i) = convert(x)?;
            args.push(y);
            indices.push(i);
        }
        let mut repl: Vec<(Expr, Index)> = vec![];
        for x in &args {
            let Node::Func(Func::KroneckerDelta, ka) = x.node() else {
                continue;
            };
            let (i, j) = (&ka[0], &ka[1]);
            let mut k: Vec<Expr> = vec![i.clone(), j.clone()];
            for y in [i, j] {
                if let Some((_, Index::Set(s))) = repl.iter().find(|(r, _)| r == y) {
                    k.extend(s.iter().cloned());
                }
            }
            let ks = Index::set(k);
            if let Index::Set(members) = &ks {
                for m in members {
                    match repl.iter_mut().find(|(r, _)| r == m) {
                        Some((_, v)) => *v = ks.clone(),
                        None => repl.push((m.clone(), ks.clone())),
                    }
                }
            }
        }
        let mut newargs = vec![];
        let mut flat = vec![];
        for (x, inds) in args.into_iter().zip(indices) {
            if matches!(x.node(), Node::Func(Func::KroneckerDelta, _)) {
                continue;
            }
            newargs.push(x);
            for j in inds {
                let r = match &j {
                    Index::One(e) => repl.iter().find(|(k, _)| k == e).map(|(_, v)| v.clone()),
                    Index::Set(_) => None,
                };
                flat.push(r.unwrap_or(j));
            }
        }
        let (groups, ret) = diagonal_indices(&flat);
        let tp = product::tensor_product(&ctx, newargs)?;
        if !groups.is_empty() {
            return Ok((diagonal::diagonal(&ctx, &tp, groups, false)?, ret));
        }
        return Ok((tp, ret));
    }
    if mx::is(e, M::MatrixElement) {
        let inds: Vec<Index> = e.args()[1..].iter().cloned().map(Index::One).collect();
        let (groups, ret) = diagonal_indices(&inds);
        let base = e.args()[0].clone();
        if !groups.is_empty() {
            return Ok((diagonal::diagonal(&ctx, &base, groups, false)?, ret));
        }
        return Ok((base, ret));
    }
    if is(e, A::ArrayElement) {
        let inds: Vec<Index> = e.args()[1].args().iter().cloned().map(Index::One).collect();
        let (groups, ret) = diagonal_indices(&inds);
        let base = e.args()[0].clone();
        if !groups.is_empty() {
            return Ok((diagonal::diagonal(&ctx, &base, groups, false)?, ret));
        }
        return Ok((base, ret));
    }
    match indexed::kind(e) {
        Some(indexed::Kind::Indexed) => {
            let inds: Vec<Index> = e.args()[1..].iter().cloned().map(Index::One).collect();
            let (groups, ret) = diagonal_indices(&inds);
            let base = e.args()[0].clone();
            if !groups.is_empty() {
                return Ok((diagonal::diagonal(&ctx, &base, groups, false)?, ret));
            }
            return Ok((base, ret));
        }
        Some(indexed::Kind::Base) => return Err(Error::NotImplemented(String::new())),
        _ => {}
    }
    match e.node() {
        Node::Func(Func::KroneckerDelta, a) => Ok((
            e.clone(),
            vec![Index::One(a[0].clone()), Index::One(a[1].clone())],
        )),
        Node::Add(_) => convert_add(e, &crate::order::sympy_args(e)),
        Node::Pow([b, x]) => {
            let (sub, subindices) = convert(b)?;
            if subindices.is_empty() && !super::is_array_expr(&sub) && !super::is_codegen(&sub) {
                return Ok((e.clone(), vec![]));
            }
            if let Some(n) = mx::as_int(x).filter(|&n| n >= 1) {
                if n == 1 {
                    return Ok((sub, subindices));
                }
                let n = n as usize;
                let groups = if subindices.is_empty() {
                    vec![]
                } else {
                    vec![
                        (0..n).map(|i| 2 * i).collect(),
                        (0..n).map(|i| 2 * i + 1).collect(),
                    ]
                };
                let tp = product::tensor_product(&ctx, vec![sub; n])?;
                return Ok((diagonal::diagonal(&ctx, &tp, groups, false)?, subindices));
            }
            fn contains(e: &Expr, symbol: &Expr) -> bool {
                e == symbol || e.args().iter().any(|arg| contains(arg, symbol))
            }
            for index in &subindices {
                let members = match index {
                    Index::One(e) => std::slice::from_ref(e),
                    Index::Set(members) => members.as_slice(),
                };
                for member in members {
                    if ctx
                        .free_symbols(member)
                        .iter()
                        .any(|symbol| contains(x, symbol))
                    {
                        return Err(Error::NotImplemented(format!(
                            "cannot convert power with exponent depending on the array indices: {}",
                            crate::display::to_str(e)
                        )));
                    }
                }
            }
            let d = ctx.dummy(Some("d"), &[], None)?;
            let body = ctx.pow(&d, x)?;
            let function = ctx.lambda1(&d, &body)?;
            Ok((elements::apply_func(&ctx, &function, &sub)?, subindices))
        }
        Node::Func(..) | Node::Apply(..) => {
            if e.args().len() != 1 {
                return Err(Error::NotImplemented(format!(
                    "cannot convert multi-argument function to array expression: {}",
                    crate::display::to_str(e)
                )));
            }
            let (sub, subindices) = convert(&e.args()[0])?;
            if subindices.is_empty() && !super::is_array_expr(&sub) && !super::is_codegen(&sub) {
                return Ok((e.clone(), vec![]));
            }
            let f = elements::class_lambda(e)?;
            Ok((elements::apply_func(&ctx, &f, &sub)?, subindices))
        }
        _ => Ok((e.clone(), vec![])),
    }
}

/// `_convert_indexed_to_array` of a `Sum`.
fn convert_sum(e: &Expr, a: &[Expr]) -> Result<(Expr, Vec<Index>)> {
    let ctx = e.context();
    let function = &a[0];
    let limits = &a[1..];
    let (mut sub, subindices) = convert(function)?;
    let mut sum_idx: Vec<Index> = vec![];
    for l in limits {
        let v = &l.args()[0];
        let x = subindices
            .iter()
            .find(|s| s.contains(v))
            .cloned()
            .unwrap_or_else(|| Index::One(v.clone()));
        if !sum_idx.contains(&x) {
            sum_idx.push(x);
        }
    }
    sum_idx.sort_by(Index::cmp_key);
    let mut kron: Vec<Expr> = vec![];
    if let Node::Mul(_) = function.node() {
        for x in crate::order::sympy_args(function).iter() {
            let Node::Func(Func::KroneckerDelta, ka) = x.node() else {
                continue;
            };
            let mut s = vec![ka[0].clone(), ka[1].clone()];
            s.sort_by_cached_key(crate::order::sort_key);
            s.dedup();
            if s.len() == 2 {
                for y in s {
                    if !kron.contains(&y) {
                        kron.push(y);
                    }
                }
            }
        }
    }
    kron.sort_by_cached_key(crate::order::sort_key);
    if let Some(shape) = get_shape(&sub)?
        && !shape.is_empty()
    {
        for l in limits {
            let la = l.args();
            if la.len() != 3 {
                return Err(Error::InvalidArgument(
                    "not enough values to unpack (expected 3)".into(),
                ));
            }
            let i = argindex(&subindices, &la[0])?;
            let end = ctx.add([la[2].clone(), ctx.one()])?;
            if !la[1].is_zero() || shape.get(i).is_none_or(|s| *s != end) {
                return Err(Error::InvalidArgument(format!(
                    "summation index and array dimension mismatch: {}",
                    la[0]
                )));
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = vec![];
    let mut subindices: Vec<Option<Index>> = subindices.into_iter().map(Some).collect();
    if is(&sub, A::ArrayDiagonal) {
        let diags = super::groups(&sub)?;
        // A diagonal output contributes one index per group. Fewer
        // labels means its coordinates cannot be mapped reliably (for
        // example a rank-unknown vector power using matrix-only groups).
        // Keep 1.14's error rather than emitting a malformed contraction.
        let split = subindices
            .len()
            .checked_sub(diags.len())
            .ok_or_else(|| Error::Type("object of type 'NoneType' has no len()".into()))?;
        let dindices = subindices.split_off(split);
        let inner_rank = split + diags.iter().map(Vec::len).sum::<usize>();
        let mut free_positions: Vec<usize> = (0..inner_rank)
            .filter(|axis| !diags.iter().any(|group| group.contains(axis)))
            .collect();
        let mut remaining_groups = vec![];
        let mut remaining_indices = vec![];
        for (group, index) in diags.into_iter().zip(dindices) {
            if index.as_ref().is_some_and(|index| sum_idx.contains(index)) {
                groups.push(group);
            } else {
                remaining_groups.push(group);
                remaining_indices.push(index);
            }
        }
        let inner = sub.args()[0].clone();
        let (remaining_positions, new_rank) = if remaining_groups.is_empty() {
            sub = inner;
            (vec![], inner_rank)
        } else {
            // Summed groups are in INNER coordinates; translate them,
            // ordinary free axes and remaining group labels through the
            // new diagonal before building any contraction.
            let map = |axes: &[usize]| -> Result<Vec<usize>> {
                super::utils::diagonal_push_up(&remaining_groups, axes, inner_rank)
                    .into_iter()
                    .map(|position| {
                        position.ok_or_else(|| Error::Index("list index out of range".into()))
                    })
                    .collect()
            };
            free_positions = map(&free_positions)?;
            groups = groups
                .iter()
                .map(|group| map(group))
                .collect::<Result<_>>()?;
            let anchors: Vec<usize> = remaining_groups.iter().map(|group| group[0]).collect();
            let positions = map(&anchors)?;
            let new_rank = inner_rank
                - remaining_groups
                    .iter()
                    .map(|group| group.len() - 1)
                    .sum::<usize>();
            sub = diagonal::diagonal(&ctx, &inner, remaining_groups, false)?;
            (positions, new_rank)
        };
        let mut remapped = vec![None; new_rank];
        for (position, index) in free_positions.into_iter().zip(subindices) {
            remapped[position] = index;
        }
        for (position, index) in remaining_positions.into_iter().zip(remaining_indices) {
            remapped[position] = index;
        }
        subindices = remapped;
    }
    let mut axes: Vec<(Index, Vec<usize>)> = vec![];
    let in_kron = |ind: &Index| match ind {
        Index::One(x) => kron.contains(x),
        Index::Set(v) => v.iter().any(|x| kron.contains(x)),
    };
    for (i, slot) in subindices.iter_mut().enumerate() {
        let Some(ind) = slot.clone() else {
            continue;
        };
        if sum_idx.contains(&ind) && !in_kron(&ind) {
            match axes.iter_mut().find(|(k, _)| *k == ind) {
                Some((_, v)) => v.push(i),
                None => axes.push((ind.clone(), vec![i])),
            }
            *slot = None;
        }
    }
    for (k, v) in axes {
        if in_kron(&k) {
            continue;
        }
        groups.push(v);
    }
    let free: Vec<Index> = subindices.into_iter().flatten().collect();
    let c = contraction::contraction(&ctx, &sub, groups)?;
    Ok((c, free))
}

/// `_convert_indexed_to_array` of an `Add`: the terms brought to the same
/// indices, in the same order.
fn convert_add(e: &Expr, a: &[Expr]) -> Result<(Expr, Vec<Index>)> {
    let ctx = e.context();
    let mut args = vec![];
    let mut indices = vec![];
    for x in a {
        let (y, i) = convert(x)?;
        args.push(y);
        indices.push(i);
    }
    let mut index0: Vec<Index> = vec![];
    let mut shape0: Vec<Expr> = vec![];
    for (arg, inds) in args.iter().zip(&indices) {
        let missing: Vec<Index> = inds
            .iter()
            .filter(|i| !index0.contains(i))
            .cloned()
            .collect();
        index0.extend(inds.iter().filter(|i| missing.contains(i)).cloned());
        let shape = get_shape(arg)?
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        for (i, x) in inds.iter().enumerate() {
            if missing.contains(x) {
                shape0.push(
                    shape
                        .get(i)
                        .cloned()
                        .ok_or_else(|| Error::Index("tuple index out of range".into()))?,
                );
            }
        }
    }
    for k in 0..args.len() {
        let mut inds = indices[k].clone();
        if inds.len() < index0.len() {
            let pos: Vec<usize> = (0..index0.len())
                .filter(|&i| !inds.contains(&index0[i]))
                .collect();
            let mshape: Vec<Expr> = pos.iter().map(|&i| shape0[i].clone()).collect();
            let mut new: Vec<Index> = pos.iter().map(|&j| index0[j].clone()).collect();
            new.extend(inds);
            inds = new;
            let one = elements::one_array(&ctx, mshape)?;
            args[k] = product::tensor_product(&ctx, vec![one, args[k].clone()])?;
        }
        let p: Vec<i64> = index0
            .iter()
            .map(|j| {
                inds.iter()
                    .position(|x| x == j)
                    .map(|p| p as i64)
                    .ok_or_else(|| Error::InvalidArgument("index is not in tuple".into()))
            })
            .collect::<Result<_>>()?;
        let q = super::perm::from_array(&p)?;
        args[k] = permute::permute_dims(&ctx, &args[k], &q)?;
    }
    Ok((add::array_add(&ctx, args)?, index0))
}

/// `convert_indexed_to_array(expr, first_indices)`.
pub fn convert_indexed_to_array(e: &Expr, first_indices: Option<Vec<Expr>>) -> Result<Expr> {
    let ctx = e.context();
    let (mut result, mut indices) = convert(e)?;
    if indices.iter().any(Index::is_int) {
        let inds = indices
            .iter()
            .map(|i| match i {
                Index::One(x) => Ok(x.clone()),
                Index::Set(v) => ctx.finite_set(v.clone(), true),
            })
            .collect::<Result<Vec<_>>>()?;
        result = elements::array_element(&ctx, &result, inds)?;
        indices = vec![];
    }
    let Some(first) = first_indices.filter(|f| !f.is_empty()) else {
        return Ok(result);
    };
    let is_in = |elem: &Index, list: &[Index]| -> bool {
        if list.contains(elem) {
            return true;
        }
        match elem {
            Index::One(x) => list.iter().any(|i| i.contains(x)),
            Index::Set(_) => false,
        }
    };
    let mut first: Vec<Index> = first
        .into_iter()
        .map(|x| {
            indices
                .iter()
                .find(|i| i.contains(&x))
                .cloned()
                .unwrap_or(Index::One(x))
        })
        .collect();
    first.retain(|index| is_in(index, &indices));
    let extra: Vec<Index> = indices
        .iter()
        .filter(|i| !is_in(i, &first))
        .cloned()
        .collect();
    first.extend(extra);
    let get_pos = |elem: &Index| -> Result<i64> {
        if let Some(p) = first.iter().position(|x| x == elem) {
            return Ok(p as i64);
        }
        if let Index::One(x) = elem {
            for (i, e) in first.iter().enumerate() {
                if e.contains(x) {
                    return Ok(i as i64);
                }
            }
        }
        Err(Error::InvalidArgument("not found".into()))
    };
    let pos = indices.iter().map(get_pos).collect::<Result<Vec<_>>>()?;
    let p = super::editor::py_invert(&pos)?;
    if is(&result, A::ArrayAdd) {
        let args = result
            .args()
            .iter()
            .map(|a| permute::permute_dims(&ctx, a, &p))
            .collect::<Result<Vec<_>>>()?;
        return add::array_add(&ctx, args);
    }
    permute::permute_dims(&ctx, &result, &p)
}
