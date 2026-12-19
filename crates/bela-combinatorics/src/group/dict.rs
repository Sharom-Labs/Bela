//! Insertion-ordered maps, as the Python dicts SymPy keeps transversals
//! and straight-line programs in.

use std::collections::HashMap;
use std::hash::Hash;

use crate::perm::Af;

/// A dict with keys in insertion order (an overwrite keeps the key's
/// place, as in Python).
#[derive(Clone, Debug)]
pub struct OrdDict<K, V> {
    items: Vec<(K, V)>,
    index: HashMap<K, usize>,
}

impl<K: Clone + Eq + Hash, V> Default for OrdDict<K, V> {
    fn default() -> Self {
        OrdDict {
            items: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<K: Clone + Eq + Hash, V> OrdDict<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, k: K, v: V) {
        match self.index.get(&k) {
            Some(&i) => self.items[i].1 = v,
            None => {
                self.index.insert(k.clone(), self.items.len());
                self.items.push((k, v));
            }
        }
    }

    pub fn get(&self, k: &K) -> Option<&V> {
        self.index.get(k).map(|&i| &self.items[i].1)
    }

    pub fn contains(&self, k: &K) -> bool {
        self.index.contains_key(k)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[(K, V)] {
        &self.items
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.items.iter().map(|e| &e.0)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.items.iter().map(|e| &e.1)
    }
}

impl<K: Clone + Eq + Hash, V> FromIterator<(K, V)> for OrdDict<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut d = OrdDict::new();
        for (k, v) in iter {
            d.insert(k, v);
        }
        d
    }
}

/// A basic transversal: point -> coset representative.
pub type Transversal = OrdDict<usize, Af>;

/// A straight-line program per point of a basic orbit: the indices of
/// the generators whose product is the transversal element.
pub type Slps = OrdDict<usize, Vec<usize>>;
