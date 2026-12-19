//! Index bookkeeping (`sympy/tensor/array/expressions/utils.py`): moving
//! axis numbers across contractions and diagonals, and the positions of
//! the axes among the arguments of a tensor product.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeMap;

use crate::error::{Error, Result};

/// `_get_mapping_from_subranks(subranks)`: for each axis of the tensor
/// product, the argument and the axis within it.
pub fn mapping_from_subranks(subranks: &[usize]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    for (i, &r) in subranks.iter().enumerate() {
        for j in 0..r {
            out.push((i, j));
        }
    }
    out
}

/// `_sort_contraction_indices`: each group sorted, the groups by their
/// smallest axis.
pub fn sort_contraction_indices(groups: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = groups
        .iter()
        .map(|g| {
            let mut g = g.clone();
            g.sort_unstable();
            g
        })
        .collect();
    // `min(())` raises; an empty group sorts first.
    out.sort_by_key(|g| g.first().copied());
    out
}

/// `_build_push_indices_up_func_transformation(flat)`: the axis after the
/// contraction of the axes `flat` (sorted), `None` for a contracted one.
pub fn push_up_transform(flat: &[usize]) -> impl Fn(usize) -> Option<usize> + '_ {
    let mut shifts: BTreeMap<usize, usize> = BTreeMap::new();
    shifts.insert(0, 0);
    let mut i = 0;
    let mut cumulative = 0;
    while i < flat.len() {
        let mut j = 1;
        while i + j < flat.len() {
            if flat[i] + j != flat[i + j] {
                break;
            }
            j += 1;
        }
        cumulative += j;
        shifts.insert(flat[i], cumulative);
        i += j;
    }
    move |idx: usize| {
        if flat.contains(&idx) {
            return None;
        }
        let shift = shifts
            .range(..=idx)
            .next_back()
            .map(|(_, v)| *v)
            .unwrap_or(0);
        Some(idx - shift)
    }
}

/// `_build_push_indices_down_func_transformation(flat)`: the axis before
/// the contraction of the axes `flat` (sorted, not empty).
pub fn push_down_transform(flat: &[usize]) -> Result<impl Fn(usize) -> usize + '_> {
    let last = *flat
        .last()
        .ok_or_else(|| Error::Index("list index out of range".into()))?;
    let n = last + 2;
    let shifts: Vec<usize> = (0..n).filter(|i| !flat.contains(i)).collect();
    Ok(move |j: usize| {
        if j < shifts.len() {
            shifts[j]
        } else {
            j + shifts[shifts.len() - 1] + 1 - shifts.len()
        }
    })
}

/// The sorted axes of all the groups.
pub fn flatten_sorted(groups: &[Vec<usize>]) -> Vec<usize> {
    let mut flat: Vec<usize> = groups.iter().flatten().copied().collect();
    flat.sort_unstable();
    flat
}

/// `ArrayContraction._push_indices_down(contraction_indices, indices)`.
pub fn contraction_push_down(groups: &[Vec<usize>], indices: &[usize]) -> Result<Vec<usize>> {
    let flat = flatten_sorted(groups);
    let t = push_down_transform(&flat)?;
    Ok(indices.iter().map(|&i| t(i)).collect())
}

/// `ArrayContraction._push_indices_up(contraction_indices, indices)`.
pub fn contraction_push_up(groups: &[Vec<usize>], indices: &[usize]) -> Vec<Option<usize>> {
    let flat = flatten_sorted(groups);
    let t = push_up_transform(&flat);
    indices.iter().map(|&i| t(i)).collect()
}

/// A position of `ArrayDiagonal._get_positions_shape`: a free axis, or a
/// diagonalized group of axes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Pos {
    Axis(usize),
    Group(Vec<usize>),
}

/// `ArrayDiagonal._get_positions_shape(range(rank), diagonal_indices)`'s
/// positions.
pub fn diagonal_positions(rank: usize, groups: &[Vec<usize>]) -> Vec<Pos> {
    let mut out: Vec<Pos> = (0..rank)
        .filter(|i| !groups.iter().any(|g| g.contains(i)))
        .map(Pos::Axis)
        .collect();
    out.extend(groups.iter().map(|g| Pos::Group(g.clone())));
    out
}

/// `ArrayDiagonal._push_indices_down(diagonal_indices, indices, rank)`.
pub fn diagonal_push_down(
    groups: &[Vec<usize>],
    indices: &[usize],
    rank: usize,
) -> Vec<Option<Pos>> {
    let positions = diagonal_positions(rank, groups);
    indices.iter().map(|&x| positions.get(x).cloned()).collect()
}

/// `ArrayDiagonal._push_indices_up(diagonal_indices, indices, rank)`.
pub fn diagonal_push_up(
    groups: &[Vec<usize>],
    indices: &[usize],
    rank: usize,
) -> Vec<Option<usize>> {
    let positions = diagonal_positions(rank, groups);
    indices
        .iter()
        .map(|&x| {
            positions.iter().position(|p| match p {
                Pos::Axis(a) => *a == x,
                Pos::Group(g) => g.contains(&x),
            })
        })
        .collect()
}

/// For each argument, its contracted axes and their destination argument/axis.
pub type ContractionLinks = BTreeMap<usize, BTreeMap<usize, (usize, usize)>>;

/// `_get_contraction_links(args, subranks, *contraction_indices)` for pairwise
/// contractions. Multi-slot groups have no pairwise-link representation.
pub fn contraction_links(subranks: &[usize], groups: &[Vec<usize>]) -> Result<ContractionLinks> {
    let mapping = mapping_from_subranks(subranks);
    let mut links: BTreeMap<usize, BTreeMap<usize, (usize, usize)>> = BTreeMap::new();
    for g in groups {
        if g.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "contraction group {g:?} cannot be expressed as pairwise links"
            )));
        }
        let (a1, p1) = mapping[g[0]];
        let (a2, p2) = mapping[g[1]];
        links.entry(a1).or_default().insert(p1, (a2, p2));
        links.entry(a2).or_default().insert(p2, (a1, p1));
    }
    Ok(links)
}

/// Whether an ordinary scalar expression encloses an array-operation node.
/// Scalar arithmetic can wrap rank-zero contractions without carrying shape.
pub fn contains_array_operation(e: &crate::Expr) -> bool {
    super::is_codegen(e) || e.args().iter().any(contains_array_operation)
}

/// `_apply_permutation_to_list(perm, target_list)`: `new[perm(i)] = e`.
pub fn apply_permutation_to_list<T: Clone>(af: &[usize], target: &[T]) -> Vec<Option<T>> {
    let mut out = vec![None; af.len()];
    for (i, e) in target.iter().enumerate() {
        out[af[i]] = Some(e.clone());
    }
    out
}

/// `list(accumulate([0] + v))`.
pub fn cumulative(v: &[usize]) -> Vec<usize> {
    let mut out = Vec::with_capacity(v.len() + 1);
    let mut acc = 0;
    out.push(0);
    for x in v {
        acc += x;
        out.push(acc);
    }
    out
}
