//! `TensorElement`: a tensor with some of its free indices given values.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::OnceLock;

use super::arrays::{Arr, Repl, Val, extract_data as data_of, val_arr, val_from};
use super::expr::get_free_indices;
use super::{T, is_tens_expr, is_tensor, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::opaque::OpaqueClass;

static DICT_CLASS: OnceLock<OpaqueClass> = OnceLock::new();

/// Register `Dict` (from the bindings).
pub fn set_dict_class(c: OpaqueClass) {
    let _ = DICT_CLASS.set(c);
}

/// `Dict(pairs)`: the `Tuple(key, value)` items in `ordered` order.
fn dict(ctx: &Context, pairs: &[(Expr, Expr)]) -> Result<Expr> {
    let Some(c) = DICT_CLASS.get() else {
        return bela_core::containers::dict(ctx, pairs.to_vec());
    };
    let mut items = pairs
        .iter()
        .map(|(k, v)| ctx.tuple(&[k.clone(), v.clone()]))
        .collect::<Result<Vec<_>>>()?;
    crate::order::ordered(&mut items);
    ctx.opaque(c, &items)
}

/// The `(index, value)` pairs of the index map.
pub fn index_map(e: &Expr) -> Vec<(Expr, Expr)> {
    e.args()[1]
        .args()
        .iter()
        .filter(|p| p.args().len() == 2)
        .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
        .collect()
}

/// `TensorElement(expr, index_map)`.
pub fn new(ctx: &Context, expr: &Expr, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
    if !is_tensor(expr) {
        if !is_tens_expr(expr) {
            return Err(Error::Type(format!("{expr} is not a tensor expression")));
        }
        let args = expr
            .args()
            .iter()
            .map(|a| new(ctx, a, pairs.clone()))
            .collect::<Result<Vec<_>>>()?;
        return ctx.rebuild(expr.node(), args);
    }
    let free = get_free_indices(expr)?;
    let mut map: Vec<(Expr, Expr)> = vec![];
    for (k, v) in pairs {
        let k = free
            .iter()
            .rev()
            .find(|i| i.args()[0] == k)
            .cloned()
            .unwrap_or(k);
        match map.iter_mut().find(|(a, _)| *a == k) {
            Some(x) => x.1 = v,
            None => map.push((k, v)),
        }
    }
    map.retain(|(k, _)| free.contains(k));
    if map.is_empty() {
        return Ok(expr.clone());
    }
    let d = dict(ctx, &map)?;
    Ok(raw(ctx, T::TensorElement, vec![expr.clone(), d]))
}

/// The free indices of a `TensorElement`: its expression's, less those
/// given values.
pub fn free_indices(e: &Expr) -> Result<Vec<Expr>> {
    let keys: Vec<Expr> = index_map(e).into_iter().map(|(k, _)| k).collect();
    Ok(get_free_indices(&e.args()[0])?
        .into_iter()
        .filter(|i| !keys.contains(i))
        .collect())
}

/// `TensorElement._extract_data(replacement_dict)`.
pub fn extract_data(e: &Expr, repl: &Repl) -> Result<(Vec<Expr>, Val)> {
    let (ret, array) = data_of(&e.args()[0], repl)?;
    let map = index_map(e);
    let a = val_arr(&array);
    let fixed: Vec<Option<usize>> = ret
        .iter()
        .map(|i| {
            map.iter()
                .find(|(k, _)| k == i)
                .map(|(_, v)| crate::array_expr::to_usize(v))
                .transpose()
        })
        .collect::<Result<_>>()?;
    let kept: Vec<usize> = (0..ret.len()).filter(|&k| fixed[k].is_none()).collect();
    let shape: Vec<usize> = kept.iter().map(|&k| a.shape[k]).collect();
    let mut data = vec![];
    let n: usize = shape.iter().product();
    for i in 0..n {
        let c = crate::array::coordinates(i, &shape);
        let mut idx = vec![0; ret.len()];
        let mut ci = 0;
        for (k, f) in fixed.iter().enumerate() {
            idx[k] = match f {
                Some(v) => *v,
                None => {
                    ci += 1;
                    c[ci - 1]
                }
            };
        }
        data.push(a.data[crate::array::offset(&idx, &a.shape)].clone());
    }
    let ret_indices: Vec<Expr> = ret
        .iter()
        .filter(|i| !map.iter().any(|(k, _)| k == *i))
        .cloned()
        .collect();
    let v = if shape.is_empty() {
        Val::Scalar(data.remove(0))
    } else {
        val_from(Arr { shape, data })
    };
    Ok((ret_indices, v))
}

#[cfg(test)]
#[path = "element/tests.rs"]
mod tests;
