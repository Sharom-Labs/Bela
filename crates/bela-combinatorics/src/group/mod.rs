//! Permutation groups (SymPy's `PermutationGroup`), with the state SymPy
//! caches on a group: the base and strong generating set from
//! Schreier-Sims, the basic orbits and transversals, the product
//! replacement generators, and the answers to property queries.
//!
//! The algorithms are split by concept: [`orbits`] and [`bsgs`] are the
//! free functions on generators, [`schreier_sims`] builds a BSGS,
//! [`random`] holds the randomized methods, [`baseswap`], [`search`]
//! (subgroup search, centralizers), [`series`] (normal closure, derived
//! and lower central series), [`props`] (the `is_*` queries), [`blocks`],
//! [`cosets`] and [`generate`] (enumerating elements).

pub mod baseswap;
pub mod blocks;
pub mod bsgs;
pub mod cosets;
pub mod dict;
pub mod generate;
pub mod homomorphism;
pub mod named;
pub mod orbits;
pub mod props;
pub mod random;
pub mod schreier_sims;
pub mod search;
pub mod series;
pub mod sylow;

use num_bigint::BigInt;

use crate::perm::{self, Af};
use dict::{OrdDict, Slps, Transversal};

/// A permutation group and its cached state.
#[derive(Clone, Debug, Default)]
pub struct PermGroup {
    pub gens: Vec<Af>,
    pub degree: usize,
    pub order: Option<BigInt>,
    /// Whether `order` is SymPy's `factorial(n)` (an `Integer`), not a Python int.
    pub order_is_integer: bool,
    pub elements: Vec<Af>,
    pub center: Option<Vec<Af>>,
    pub is_abelian: Option<bool>,
    pub is_transitive: Option<bool>,
    pub is_sym: Option<bool>,
    pub is_alt: Option<bool>,
    pub is_primitive: Option<bool>,
    pub is_nilpotent: Option<bool>,
    pub is_solvable: Option<bool>,
    pub is_trivial: Option<bool>,
    pub transitivity_degree: Option<usize>,
    pub max_div: Option<usize>,
    pub is_perfect: Option<bool>,
    pub is_cyclic: Option<bool>,
    pub is_dihedral: Option<bool>,
    pub base: Vec<usize>,
    pub strong_gens: Vec<Af>,
    /// `_strong_gens_slp`: each strong generator as a word in others.
    pub strong_gens_slp: OrdDict<Af, Vec<Af>>,
    pub basic_orbits: Vec<Vec<usize>>,
    pub transversals: Vec<Transversal>,
    /// `_transversal_slp`, the words as indices into `strong_gens`.
    pub transversal_slp: Vec<Slps>,
    /// `_random_gens`, the state of the product replacement algorithm.
    pub random_gens: Vec<Af>,
}

impl PermGroup {
    /// The group on already normalized generators (as
    /// `PermutationGroup.__init__` sets it up).
    pub fn from_gens(gens: Vec<Af>) -> PermGroup {
        let degree = gens.first().map_or(0, |g| g.len());
        PermGroup {
            gens,
            degree,
            ..PermGroup::default()
        }
    }

    /// `PermutationGroup(*gens, dups=..., degree=...)`: the generators
    /// resized to a common degree, duplicates removed (`dups`), and the
    /// identity dropped when there are others. An empty list gives the
    /// trivial group of degree 0.
    pub fn normalize_gens(mut gens: Vec<Af>, dups: bool, degree: Option<usize>) -> Vec<Af> {
        if gens.is_empty() {
            gens.push(Vec::new());
        }
        let first = gens[0].len();
        if gens.iter().any(|g| g.len() != first) {
            let d = degree.unwrap_or_else(|| gens.iter().map(|g| g.len()).max().unwrap());
            for g in gens.iter_mut() {
                if g.len() != d {
                    // `Permutation(g, size=d)` (only grows).
                    if g.len() < d {
                        let l = g.len();
                        g.extend(l..d);
                    }
                }
            }
        }
        if dups {
            let mut out: Vec<Af> = Vec::new();
            for g in gens {
                if !out.contains(&g) {
                    out.push(g);
                }
            }
            gens = out;
        }
        if gens.len() > 1 {
            let degree = gens[0].len();
            gens.retain(|g| !perm::is_identity(g));
            if gens.is_empty() {
                gens.push(perm::identity(degree));
            }
        }
        gens
    }

    pub fn identity(&self) -> Af {
        perm::identity(self.degree)
    }

    /// `is_trivial`.
    pub fn is_trivial(&mut self) -> bool {
        if self.is_trivial.is_none() {
            self.is_trivial = Some(self.gens.len() == 1 && perm::is_identity(&self.gens[0]));
        }
        self.is_trivial.unwrap()
    }
}
