//! `Tensor`: a tensor head with indices.
#[allow(unused_imports)]
use crate::prelude::*;

use super::expr::{get_free_indices, get_indices, replace_indices};
use super::structure::IndexStructure;
use super::{T, index_type, is_index, is_up, name, neg, raw, value_error};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};

/// `Tensor._parse_indices(head, indices)`: symbols (and minus symbols) as
/// indices of the head's types.
pub fn parse_indices(head: &Expr, indices: Vec<Expr>) -> Result<Vec<Expr>> {
    let ctx = head.context();
    let types = super::head_index_types(head);
    let mut out = Vec::with_capacity(indices.len());
    for (i, index) in indices.into_iter().enumerate() {
        let typ = || {
            types
                .get(i)
                .cloned()
                .ok_or_else(|| Error::Index("list index out of range".into()))
        };
        match index.node() {
            Node::Symbol(_) => out.push(raw(
                &ctx,
                T::TensorIndex,
                vec![index.clone(), typ()?, ctx.boolean(true)],
            )),
            Node::Mul(_) => {
                let (c, e) = ctx.as_coeff_mul_expr(&index);
                if c == ctx.int(-1) && matches!(e.node(), Node::Symbol(_)) {
                    out.push(raw(
                        &ctx,
                        T::TensorIndex,
                        vec![e, typ()?, ctx.boolean(false)],
                    ));
                } else {
                    return Err(value_error(format!("index not understood: {index}")));
                }
            }
            _ if is_index(&index) => out.push(index),
            _ => {
                return Err(Error::Type(format!(
                    "wrong type for index: {index} is <class '{}'>",
                    crate::order::class_name(&index)
                )));
            }
        }
    }
    Ok(out)
}

/// `Tensor(head, indices)`.
pub fn tensor(ctx: &Context, head: &Expr, indices: Vec<Expr>) -> Result<Expr> {
    let indices = parse_indices(head, indices)?;
    IndexStructure::from_indices(&indices)?;
    if super::head::head_rank(head) != indices.len() {
        return Err(value_error("wrong number of indices"));
    }
    Ok(raw(
        ctx,
        T::Tensor,
        vec![head.clone(), ctx.tuple(&indices)?],
    ))
}

/// `tensor._set_indices(*indices)`: the tensor with new indices, done.
pub fn set_indices(t: &Expr, indices: &[Expr]) -> Result<Expr> {
    let ctx = t.context();
    if indices.len() != super::expr::ext_rank(t)? {
        return Err(value_error("indices length mismatch"));
    }
    let new = rebuild(&ctx, t, indices.to_vec())?;
    super::expr::doit(&new, true)
}

/// `t.func(t.args[0], indices)`: a `Tensor` or a `WildTensor`.
pub(crate) fn rebuild(ctx: &Context, t: &Expr, indices: Vec<Expr>) -> Result<Expr> {
    if super::is(t, T::WildTensor) {
        super::wild::wild_tensor(ctx, super::component(t), indices)
    } else {
        tensor(ctx, super::component(t), indices)
    }
}

/// `tensor.substitute_indices(*index_tuples)`.
pub fn substitute_indices(t: &Expr, tuples: &[(Expr, Expr)]) -> Result<Expr> {
    let mut indices = vec![];
    for index in super::tensor_indices(t) {
        let mut found = None;
        for (old, new) in tuples {
            if name(index) == name(old) && index_type(index) == index_type(old) {
                found = Some(if is_up(index) == is_up(old) {
                    new.clone()
                } else {
                    neg_any(new)?
                });
                break;
            }
        }
        indices.push(found.unwrap_or_else(|| index.clone()));
    }
    super::head::call(super::component(t), indices)
}

/// `-x` of an index or an expression.
pub(crate) fn neg_any(x: &Expr) -> Result<Expr> {
    if is_index(x) {
        return Ok(neg(x));
    }
    super::expr::neg(x)
}

/// `tensor._get_symmetrized_forms()`: the tensor under every permutation
/// its symmetry allows, with signs.
pub fn symmetrized_forms(t: &Expr) -> Result<Vec<Expr>> {
    let ctx = t.context();
    let head = super::component(t);
    let gens = super::symmetry::generators(super::head_symmetry(head))?;
    let rank = super::head::head_rank(head);
    let mut new: Vec<Expr> = vec![t.clone()];
    let mut old: Option<Vec<Expr>> = None;
    while old.as_ref().is_none_or(|o| !same_set(o, &new)) {
        old = Some(new.clone());
        for tens in old.clone().unwrap() {
            for g in &gens {
                let inds = get_indices(&tens)?;
                let per: Vec<usize> = (0..rank).map(|i| g[i]).collect();
                let sign = g[rank] as i64 - rank as i64;
                let map: Vec<(Expr, Expr)> = inds
                    .iter()
                    .cloned()
                    .zip(per.iter().map(|&i| inds[i].clone()))
                    .collect();
                // `dict(zip(...))`: a later key wins.
                let mut repl: Vec<(Expr, Expr)> = vec![];
                for (k, v) in map {
                    match repl.iter_mut().find(|(a, _)| *a == k) {
                        Some(e) => e.1 = v,
                        None => repl.push((k, v)),
                    }
                }
                let r = replace_indices(&tens, &repl)?;
                let signed = if sign % 2 == 0 {
                    super::expr::times(&ctx, &ctx.one(), &r)?
                } else {
                    super::expr::times(&ctx, &ctx.int(-1), &r)?
                };
                if !new.contains(&signed) {
                    new.push(signed);
                }
            }
        }
    }
    Ok(new)
}

fn same_set(a: &[Expr], b: &[Expr]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// `tensor.contract_metric(g)`.
pub fn contract_metric(t: &Expr, g: &Expr) -> Result<Expr> {
    let ctx = t.context();
    if super::component(t) != g {
        return Ok(t.clone());
    }
    let s = IndexStructure::from_indices(super::tensor_indices(t))?;
    if !s.free.is_empty() {
        return Ok(t.clone());
    }
    let antisym = metric_antisym(g)?;
    let typ = super::head_index_types(g)[0].clone();
    let mut sign = super::dim(&typ).clone();
    if antisym == Some(1) {
        let (dp0, dp1) = s.dum[0];
        if dp0 < dp1 {
            sign = ctx.neg(&sign)?;
        }
    }
    Ok(sign)
}

/// The kind of metric `g` is: 1 antisymmetric, 0 symmetric, `None` without
/// symmetry.
pub(crate) fn metric_antisym(g: &Expr) -> Result<Option<i64>> {
    let ctx = g.context();
    let sym = super::head_symmetry(g);
    if *sym == super::symmetry::fully_symmetric(&ctx, -2)? {
        return Ok(Some(1));
    }
    if *sym == super::symmetry::fully_symmetric(&ctx, 2)? {
        return Ok(Some(0));
    }
    if *sym == super::symmetry::no_symmetry(&ctx, 2)? {
        return Ok(None);
    }
    Err(Error::NotImplemented(String::new()))
}

/// `tensor._eval_partial_derivative(s)`.
pub fn eval_partial_derivative(t: &Expr, s: &Expr) -> Result<Expr> {
    let ctx = t.context();
    if !super::is_tensor(s) || super::component(t) != super::component(s) {
        return Ok(ctx.zero());
    }
    let mut factors: Vec<Expr> = vec![ctx.one()];
    for (count, (iself, iother)) in get_free_indices(t)?
        .iter()
        .zip(get_free_indices(s)?)
        .enumerate()
    {
        if index_type(iself) != index_type(&iother) {
            return Err(value_error("index types not compatible"));
        }
        let typ = index_type(iself);
        let metric = super::index::metric(typ)?;
        let dummy = super::new_index(&ctx, &format!("d_{count}"), typ, is_up(iself));
        let delta = super::index::delta(typ)?;
        if is_up(iself) == is_up(&iother) {
            factors.push(super::head::call(
                &delta,
                vec![iself.clone(), neg(&iother)],
            )?);
        } else {
            let m =
                metric.ok_or_else(|| Error::Type("'NoneType' object is not callable".into()))?;
            let a = super::head::call(&m, vec![iself.clone(), dummy.clone()])?;
            let b = super::head::call(&delta, vec![neg(&dummy), neg(&iother)])?;
            factors.push(super::mul::new(&ctx, vec![a, b])?);
        }
    }
    let m = super::mul::new(&ctx, factors)?;
    super::mul::doit_any(&m, false)
}
