//! CPython `list.sort` semantics for symbolic keys and native Python objects.

use std::convert::Infallible;

mod timsort;

/// Stable in-place sort with CPython's comparison schedule, including
/// partially ordered keys. A failed comparison leaves a permutation of the
/// input and returns the comparison error.
pub fn sort<T: Clone, E>(
    v: &mut [T],
    less: &mut dyn FnMut(&T, &T) -> Result<bool, E>,
) -> Result<(), E> {
    timsort::sort_for(crate::cpython::minor(), v, less)
}

/// `sorted(v, key=..., reverse=reverse)` with `lt` as the keys' `<`.
pub fn py_sort_by<T>(v: &mut Vec<T>, reverse: bool, lt: impl FnMut(&T, &T) -> bool) {
    py_sort_by_for(crate::cpython::minor(), v, reverse, lt);
}

fn py_sort_by_for<T>(minor: u8, v: &mut Vec<T>, reverse: bool, mut lt: impl FnMut(&T, &T) -> bool) {
    if v.len() < 2 {
        return;
    }
    let mut idx: Vec<usize> = (0..v.len()).collect();
    // Reversing on both sides of the stable sort keeps ties in input order.
    if reverse {
        idx.reverse();
    }
    match timsort::sort_for(minor, &mut idx, &mut |a, b| {
        Ok::<_, Infallible>(lt(&v[*a], &v[*b]))
    }) {
        Ok(()) => (),
        Err(impossible) => match impossible {},
    }
    if reverse {
        idx.reverse();
    }
    let mut slots: Vec<Option<T>> = v.drain(..).map(Some).collect();
    v.extend(idx.into_iter().map(|i| slots[i].take().unwrap()));
}

#[cfg(test)]
mod tests;
