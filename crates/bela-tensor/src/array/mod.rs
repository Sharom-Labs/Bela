//! Explicit array row-major geometry. Semantics follow SymPy 1.14 (BSD-3-Clause).
#[allow(unused_imports)]
use crate::prelude::*;
pub mod apply;
pub mod arithmetic;
pub mod creation;
pub mod deferred;
pub mod derivative;
pub mod expr;
#[cfg(test)]
mod expr_tests;
pub mod index_product;
pub mod ops;
pub mod snapshot;
pub mod storage_record;
use crate::Expr;
use std::collections::BTreeMap;
#[derive(Clone, Debug)]
pub enum Storage {
    Dense(Vec<Expr>),
    Sparse(BTreeMap<usize, Expr>),
}
#[derive(Clone, Debug)]
pub struct Array {
    pub shape: Vec<usize>,
    pub storage: Storage,
}
/// Structural array equality. Two sparse arrays compare their stored maps,
/// including explicit zeros, as in SymPy; mixed storage compares logical cells.
pub fn equal(c: &crate::Context, left: &Array, right: &Array) -> bool {
    if left.shape != right.shape {
        return false;
    }
    match (&left.storage, &right.storage) {
        (Storage::Dense(a), Storage::Dense(b)) => a == b,
        (Storage::Sparse(a), Storage::Sparse(b)) => a == b,
        (Storage::Dense(dense), Storage::Sparse(sparse))
        | (Storage::Sparse(sparse), Storage::Dense(dense)) => {
            let zero = c.zero();
            !sparse.keys().any(|&i| i >= dense.len())
                && dense
                    .iter()
                    .enumerate()
                    .all(|(i, e)| e == sparse.get(&i).unwrap_or(&zero))
        }
    }
}

/// Elementwise unary negation uses the scalar Python protocol, not
/// multiplication by -1 (which has different errors for Boolean entries).
pub fn negate(c: &crate::Context, array: &Array) -> crate::Result<Array> {
    let storage = match &array.storage {
        Storage::Dense(values) => Storage::Dense(
            values
                .iter()
                .map(|value| c.py_neg(value))
                .collect::<crate::Result<_>>()?,
        ),
        Storage::Sparse(values) => {
            let zero = c.integer(0);
            let values = values
                .iter()
                .map(|(&index, value)| Ok((index, c.py_neg(value)?)))
                .collect::<crate::Result<BTreeMap<_, _>>>()?;
            Storage::Sparse(
                values
                    .into_iter()
                    .filter(|(_, value)| *value != zero)
                    .collect(),
            )
        }
    };
    Ok(Array {
        shape: array.shape.clone(),
        storage,
    })
}

pub fn size(shape: &[usize]) -> Result<usize, String> {
    if shape.contains(&0) {
        return Ok(0);
    }
    shape.iter().try_fold(1usize, |a, b| {
        a.checked_mul(*b)
            .ok_or_else(|| "array size overflow".into())
    })
}
pub fn coordinates(mut i: usize, shape: &[usize]) -> Vec<usize> {
    let mut out = vec![0; shape.len()];
    for j in (0..shape.len()).rev() {
        if shape[j] != 0 {
            out[j] = i % shape[j];
            i /= shape[j];
        }
    }
    out
}
pub fn offset(index: &[usize], shape: &[usize]) -> usize {
    index.iter().zip(shape).fold(0, |a, (i, n)| a * n + i)
}
#[derive(Clone, Debug)]
pub enum Axis {
    Integer(isize),
    Slice(Vec<usize>),
}
pub fn selection(shape: &[usize], axes: &[Axis]) -> Result<(Vec<usize>, Vec<usize>), String> {
    if axes.len() > shape.len() {
        return Err("Wrong number of array axes".into());
    }
    let mut ranges = Vec::new();
    let mut output_shape = Vec::new();
    for (j, &n) in shape.iter().enumerate() {
        let values = match axes.get(j) {
            Some(Axis::Integer(i)) => {
                let i = if *i < 0 { *i + n as isize } else { *i };
                if i < 0 || i as usize >= n {
                    return Err("index out of range".into());
                }
                vec![i as usize]
            }
            Some(Axis::Slice(v)) => {
                output_shape.push(v.len());
                v.clone()
            }
            None => {
                output_shape.push(n);
                (0..n).collect()
            }
        };
        ranges.push(values);
    }
    let mut indices = vec![0];
    for (r, &n) in ranges.iter().zip(shape) {
        indices = indices
            .iter()
            .flat_map(|k| r.iter().map(move |i| k * n + i))
            .collect();
    }
    Ok((output_shape, indices))
}
/// Axis partition for contraction/diagonal, rejecting overlap and unequal extents.
pub fn groups(shape: &[usize], groups: &[Vec<usize>]) -> Result<Vec<usize>, String> {
    let mut used = vec![false; shape.len()];
    for group in groups {
        if group.is_empty() {
            return Err("empty axis group".into());
        }
        let n = *shape.get(group[0]).ok_or("axis out of range")?;
        for &i in group {
            if i >= shape.len() || used[i] {
                return Err("axis out of range or repeated".into());
            }
            if shape[i] != n {
                return Err("cannot contract or diagonalize axes of different dimension".into());
            }
            used[i] = true;
        }
    }
    Ok((0..shape.len()).filter(|i| !used[*i]).collect())
}
#[cfg(test)]
mod tests;

/// Validate and apply an axis permutation to a shape.
pub fn permutation(shape: &[usize], axes: &[usize]) -> Result<Vec<usize>, String> {
    let mut sorted = axes.to_vec();
    sorted.sort_unstable();
    if sorted != (0..shape.len()).collect::<Vec<_>>() {
        return Err("wrong permutation".into());
    }
    Ok(axes.iter().map(|i| shape[*i]).collect())
}

/// Project one coordinate onto a contraction/diagonal output, or discard it.
pub fn project(
    c: &[usize],
    free: &[usize],
    groups: &[Vec<usize>],
    diagonal: bool,
) -> Option<Vec<usize>> {
    if groups.iter().any(|g| g.iter().any(|i| c[*i] != c[g[0]])) {
        return None;
    }
    let mut out: Vec<_> = free.iter().map(|i| c[*i]).collect();
    if diagonal {
        out.extend(groups.iter().map(|g| c[g[0]]));
    }
    Some(out)
}

#[cfg(test)]
mod kernel_regressions;

#[cfg(test)]
mod equality_tests;
