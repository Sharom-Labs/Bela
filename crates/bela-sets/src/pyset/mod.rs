//! Portable mutable Python sets and integer-set traversal.
#[allow(unused_imports)]
use crate::prelude::*;

mod table;
pub use crate::python_hash::*;
pub use table::{PySet, int_hash};

fn py_hash(v: i64) -> u64 {
    (if v == -1 { -2 } else { v }) as u64
}

/// The iteration order of `set()` after `add`ing `values` in order
/// (duplicates are ignored, as `set.add` does).
pub fn py_set_order(values: impl IntoIterator<Item = i64>) -> Vec<i64> {
    py_set_order_by(values, |v| py_hash(*v))
}

#[cfg(test)]
mod tests;
