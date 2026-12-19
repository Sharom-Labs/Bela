//! `sympy.combinatorics`: permutations, permutation groups, the functions
//! that build or consume them, and tensor canonicalization. The algorithms
//! are the `bela-combinatorics` crate; a permutation is its expression
//! node, a group the node over its generators.

pub mod classes;
pub mod functions;
pub mod group;
pub mod group_state;
pub mod homomorphism_predicates_r35;
pub mod named;
pub mod objects;
pub mod partition_sort_key_r35;
pub mod permutation;
pub mod prufer;
pub mod subsets;
pub mod support;
pub mod tensor_can;

pub mod leftovers;

pub mod coset;
pub use coset::*;

pub mod rewriting;
pub use rewriting::*;
pub mod fsm9;

// prep-N6: descriptor-selected storage.
pub mod object_payload;

static READERS: crate::kernel::Combinatorics = crate::kernel::Combinatorics {
    try_af: support::try_af,
    is_object: |v| objects::OBJECT.get(v).is_some(),
};
static READER_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "sympy_bela.combinatorics.readers/v1",
    value: &READERS,
};
static READER_EXTENSIONS: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&READER_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { READER_EXTENSIONS }
