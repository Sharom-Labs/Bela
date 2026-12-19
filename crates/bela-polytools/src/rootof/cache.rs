//! `_reals_cache` and `_complexes_cache`: the isolating intervals of the
//! roots of each irreducible factor, keyed by the factor as a `PurePoly`
//! (its integer coefficients, highest degree first), refined in place as
//! roots are evaluated.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;
use std::sync::Mutex;

use num_bigint::BigInt;
use bela_polys_roots::{ComplexInterval, RealInterval};

use crate::expr::{Expr, WeakExpr};

/// A univariate polynomial over `ZZ` with its generator forgotten: SymPy's
/// `PurePoly` as a dictionary key.
pub type Key = Vec<BigInt>;

#[derive(Default)]
struct Caches {
    reals: HashMap<Key, Vec<RealInterval>>,
    complexes: HashMap<Key, Vec<ComplexInterval>>,
    // Immutable metadata only: never numerical approximations or intervals.
    // Weak handles prevent expression/context retention and address reuse.
    root_keys: HashMap<usize, (WeakExpr, Key, usize)>,
}

static CACHES: Mutex<Option<Caches>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Caches) -> T) -> T {
    let mut g = CACHES.lock().unwrap_or_else(|p| p.into_inner());
    f(g.get_or_insert_with(Caches::default))
}

/// Avoid rebuilding/expanding a CRootOf's polynomial for each sign check,
/// interval lookup and refinement. Nodes are immutable; their coefficient
/// key and index do not depend on precision or the current interval cache.
pub(crate) fn root_key(e: &Expr) -> Option<(Key, usize)> {
    with(|c| {
        c.root_keys
            .get(&e.id())
            .map(|(_, key, index)| (key.clone(), *index))
    })
}

pub(crate) fn set_root_key(e: &Expr, key: &Key, index: usize) {
    with(|c| {
        const LIMIT: usize = 1024;
        if c.root_keys.len() >= LIMIT {
            c.root_keys.retain(|_, (weak, _, _)| weak.is_alive());
            if c.root_keys.len() >= LIMIT {
                c.root_keys.clear();
            }
        }
        c.root_keys
            .insert(e.id(), (e.downgrade(), key.clone(), index));
    });
}

/// `_reals_cache[key]`.
pub fn reals(key: &Key) -> Option<Vec<RealInterval>> {
    with(|c| c.reals.get(key).cloned())
}

/// `_complexes_cache[key]`.
pub fn complexes(key: &Key) -> Option<Vec<ComplexInterval>> {
    with(|c| c.complexes.get(key).cloned())
}

/// `len(_reals_cache[key])`, without copying the intervals.
pub fn reals_len(key: &Key) -> Option<usize> {
    with(|c| c.reals.get(key).map(Vec::len))
}

/// `_reals_cache[key][i]`.
pub fn real(key: &Key, i: usize) -> Option<RealInterval> {
    with(|c| c.reals.get(key).and_then(|r| r.get(i)).cloned())
}

/// `_complexes_cache[key][i]`.
pub fn complex(key: &Key, i: usize) -> Option<ComplexInterval> {
    with(|c| c.complexes.get(key).and_then(|r| r.get(i)).cloned())
}

/// `_reals_cache[key] = v`.
pub fn set_reals(key: &Key, v: Vec<RealInterval>) {
    with(|c| c.reals.insert(key.clone(), v));
}

/// `_complexes_cache[key] = v`.
pub fn set_complexes(key: &Key, v: Vec<ComplexInterval>) {
    with(|c| c.complexes.insert(key.clone(), v));
}

/// `_reals_cache[key][i] = v`.
pub fn set_real(key: &Key, i: usize, v: RealInterval) {
    with(|c| {
        if let Some(r) = c.reals.get_mut(key).and_then(|r| r.get_mut(i)) {
            *r = v;
        }
    });
}

/// `_complexes_cache[key][i] = v`.
pub fn set_complex(key: &Key, i: usize, v: ComplexInterval) {
    with(|c| {
        if let Some(r) = c.complexes.get_mut(key).and_then(|r| r.get_mut(i)) {
            *r = v;
        }
    });
}

/// `key in _reals_cache` (`complex` false) or `key in _complexes_cache`.
pub fn contains(key: &Key, complex: bool) -> bool {
    with(|c| {
        if complex {
            c.complexes.contains_key(key)
        } else {
            c.reals.contains_key(key)
        }
    })
}

/// `CRootOf.clear_cache()`.
pub fn clear() {
    with(|c| *c = Caches::default());
}

#[cfg(test)]
#[path = "cache/tests.rs"]
mod tests;
