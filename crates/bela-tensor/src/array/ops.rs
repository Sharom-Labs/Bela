//! Explicit tensor algorithms over row-major native array storage.
//! Reuses the axis-validation/projection kernels shared with host bindings.
use super::expr::{dense, entries};
use super::{Array, Storage, coordinates, groups, offset, permutation, project, size};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Result};
use std::collections::BTreeMap;

fn value(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

pub fn product(c: &Context, arrays: &[Array], sparse: bool) -> Result<Array> {
    let mut shape = Vec::new();
    let mut items = vec![(0usize, c.one())];
    for a in arrays {
        shape.extend(&a.shape);
        // Sparse products need storage only for their actual entries; their
        // logical shape can exceed a machine-word element count.
        if !sparse {
            size(&shape).map_err(value)?;
        }
        let n = size(&a.shape).map_err(value)?;
        let mut out = Vec::new();
        let right = entries(a);
        for (i, e) in &items {
            for (j, f) in &right {
                let index = i
                    .checked_mul(n)
                    .and_then(|i| i.checked_add(*j))
                    .ok_or_else(|| value("array index overflow"))?;
                out.push((index, c.mul([e.clone(), f.clone()])?));
            }
        }
        items = out;
    }
    storage(c, shape, items.into_iter().collect(), sparse)
}

fn storage(
    c: &Context,
    shape: Vec<usize>,
    data: BTreeMap<usize, crate::Expr>,
    sparse: bool,
) -> Result<Array> {
    let mut a = Array {
        shape,
        storage: Storage::Sparse(data.into_iter().filter(|(_, v)| !v.is_zero()).collect()),
    };
    if !sparse {
        a.storage = Storage::Dense(dense(c, &a)?);
    }
    Ok(a)
}

pub fn contract(c: &Context, a: &Array, axes: &[Vec<usize>], diagonal: bool) -> Result<Array> {
    let free = groups(&a.shape, axes).map_err(|message| {
        if message == "cannot contract or diagonalize axes of different dimension" {
            value("cannot contract or diagonalize between axes of different dimension")
        } else {
            value(message)
        }
    })?;
    if diagonal && axes.iter().any(|g| g.len() < 2) {
        return Err(value("need at least two axes to diagonalize"));
    }
    let mut sh = free.iter().map(|i| a.shape[*i]).collect::<Vec<_>>();
    if diagonal {
        sh.extend(axes.iter().map(|g| a.shape[g[0]]));
    }
    let mut result = BTreeMap::new();
    for (i, e) in entries(a) {
        let coord = coordinates(i, &a.shape);
        let Some(out) = project(&coord, &free, axes, diagonal) else {
            continue;
        };
        let k = offset(&out, &sh);
        let old = result.remove(&k).unwrap_or_else(|| c.zero());
        result.insert(k, c.add([old, e])?);
    }
    storage(c, sh, result, matches!(a.storage, Storage::Sparse(_)))
}

pub fn permute(c: &Context, a: &Array, axes: &[usize]) -> Result<Array> {
    if axes.len() != a.shape.len() {
        return Err(value("wrong permutation size"));
    }
    let sh = permutation(&a.shape, axes).map_err(value)?;
    let result = entries(a)
        .into_iter()
        .map(|(i, e)| {
            let coord = coordinates(i, &a.shape);
            let out = axes.iter().map(|i| coord[*i]).collect::<Vec<_>>();
            (offset(&out, &sh), e)
        })
        .collect();
    storage(c, sh, result, matches!(a.storage, Storage::Sparse(_)))
}

/// Variable axes precede the expression axes, as `derive_by_array` specifies.
pub fn derive(c: &Context, a: &Array, b: &Array, array_variables: bool) -> Result<Array> {
    if array_variables
        && matches!(&b.storage, Storage::Sparse(v) if size(&b.shape).map_err(value)? > v.len())
    {
        return Err(value("cannot derive by this array"));
    }
    let mut sh = b.shape.clone();
    sh.extend(&a.shape);
    size(&sh).map_err(value)?;
    let n = size(&a.shape).map_err(value)?;
    let mut out = BTreeMap::new();
    let source = entries(a);
    for (i, x) in entries(b) {
        if array_variables && !c.diff_wrt(&x)? {
            return Err(value("cannot derive by this array"));
        }
        for (j, e) in &source {
            let d = c.derivative(e, &[(x.clone(), c.one())], true)?;
            if !d.is_zero() {
                out.insert(i * n + j, d);
            }
        }
    }
    storage(c, sh, out, matches!(a.storage, Storage::Sparse(_)))
}
