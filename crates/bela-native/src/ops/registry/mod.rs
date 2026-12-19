//! Installation-order table assembly and lookup.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::op::Op;

mod calculus;
mod combinatorics;
mod core;
mod functions;
mod geometry;
mod legacy;
mod liealgebras;
mod logic;
mod matrices;
mod numbers;
mod physics;
mod polys_algorithms;
mod polys_dense;
mod polys_domains;
mod polys_elements;
mod polys_matrices;
mod printing;
mod sets;
mod statistics;
mod utilities;

pub use legacy::OPS;

// The whole table (`crate::OPS`): the legacy per-area groups, then every module's
// `register_ops!` group (collected by build.rs into `GROUPS`). New modules
// register themselves instead of editing the legacy groups.
include!(concat!(env!("OUT_DIR"), "/registered_ops.rs"));

const fn table_len(groups: &[&[&Op]]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i < groups.len() {
        n += groups[i].len();
        i += 1;
    }
    n
}

const fn concat_table<const N: usize>(groups: &[&[&'static Op]]) -> [&'static Op; N] {
    let mut out = [groups[0][0]; N];
    let (mut k, mut i) = (0, 0);
    while i < groups.len() {
        let mut j = 0;
        while j < groups[i].len() {
            out[k] = groups[i][j];
            k += 1;
            j += 1;
        }
        i += 1;
    }
    out
}

static INSTALLED: [&Op; table_len(GROUPS)] = concat_table(GROUPS);

/// Every operation, in installation order (re-exported as `crate::OPS`).
pub static TABLE: &[&Op] = &INSTALLED;

/// The operation named `name` (`"limit"`, `"Expr.series"`) or with SymPy's
/// qualified name (`"sympy.series.limits.limit"`).
pub fn find(name: &str) -> Option<&'static Op> {
    TABLE
        .iter()
        .copied()
        .find(|op| op.name == name || op.sympy == name)
}

/// The methods of class `class` (`"Expr"`), in table order.
pub fn methods_of(class: &str) -> impl Iterator<Item = &'static Op> + '_ {
    // Class installation queries this repeatedly. Index receivers once, but
    // retain table order, including duplicates, within each receiver.
    static METHODS: OnceLock<HashMap<&'static str, Vec<&'static Op>>> = OnceLock::new();
    METHODS
        .get_or_init(|| {
            let mut methods: HashMap<_, Vec<_>> = HashMap::new();
            for &op in TABLE {
                if let Some(receiver) = op.receiver {
                    methods.entry(receiver).or_default().push(op);
                }
            }
            methods
        })
        .get(class)
        .into_iter()
        .flatten()
        .copied()
}

#[cfg(any(test, feature = "schema-shadow"))]
mod schema_table;

#[cfg(feature = "schema-shadow")]
pub mod schema_shadow;

#[cfg(test)]
#[path = "../../../tests/unit/registry/lookup_tests.rs"]
mod lookup_tests;
