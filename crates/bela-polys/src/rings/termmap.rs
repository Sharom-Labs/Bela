//! The term storage of a sparse polynomial.
//!
//! SymPy's `PolyElement` is a `dict`, so its arithmetic visits terms in
//! insertion order, including over exact domains: public items/iterators
//! expose that order even when it cannot change a mathematical coefficient.
//! Inexact domains additionally require order-sensitive arithmetic for
//! rounding. Keep that arithmetic requirement separate from storage order,
//! so exact-domain optimizations remain available.
//!
//! Reads go through `Deref` to the sorted map. Every mutation goes through
//! a method here, which keeps the recorded order in step with the `dict`
//! semantics: assigning an existing key keeps its place, a new key goes
//! last, and deleting a key closes its gap.

use std::collections::{BTreeMap, btree_map::Entry};
use std::hash::{Hash, Hasher};
use std::ops::Deref;

use crate::domain::{Coef, Dom};

use super::Monom;

#[derive(Clone, Debug, Default)]
pub struct TermMap<M = Monom> {
    map: BTreeMap<M, Coef>,
    /// The keys in insertion order. Legacy sorted-map imports have no history.
    order: Option<Vec<M>>,
    /// Whether arithmetic must follow source order to preserve rounding.
    ordered_arithmetic: bool,
}

impl<M: Ord + Clone> TermMap<M> {
    /// An empty map recording source insertion order for every domain.
    pub fn for_dom(dom: &Dom) -> TermMap<M> {
        TermMap {
            map: BTreeMap::new(),
            order: Some(Vec::new()),
            ordered_arithmetic: !dom.is_exact(),
        }
    }

    /// A map over `dom` with `terms` in the given (insertion) order; the
    /// keys must be distinct.
    pub fn from_ordered(dom: &Dom, terms: Vec<(M, Coef)>) -> TermMap<M> {
        let mut t = TermMap::for_dom(dom);
        for (m, c) in terms {
            t.insert(m, c);
        }
        t
    }

    /// Whether arithmetic must retain insertion order (an inexact domain).
    pub fn tracks_order(&self) -> bool {
        self.ordered_arithmetic
    }

    /// The sorted map.
    pub fn as_map(&self) -> &BTreeMap<M, Coef> {
        &self.map
    }

    /// The terms in SymPy's iteration order: insertion order when tracked,
    /// else sorted.
    pub fn in_order(&self) -> InOrder<'_, M> {
        match &self.order {
            Some(o) => InOrder::Tracked(o.iter(), &self.map),
            None => InOrder::Sorted(self.map.iter()),
        }
    }

    /// `d[m] = c`: an existing key keeps its place.
    pub fn insert(&mut self, m: M, c: Coef) -> Option<Coef> {
        match &mut self.order {
            Some(o) => {
                if let Some(slot) = self.map.get_mut(&m) {
                    return Some(std::mem::replace(slot, c));
                }
                o.push(m.clone());
                self.map.insert(m, c)
            }
            None => self.map.insert(m, c),
        }
    }

    /// `del d[m]` (if present).
    pub fn remove(&mut self, m: &M) -> Option<Coef> {
        let old = self.map.remove(m)?;
        if let Some(o) = &mut self.order {
            if let Some(i) = o.iter().position(|k| k == m) {
                o.remove(i);
            }
        }
        Some(old)
    }

    /// `d.pop(m)` returning the key too.
    pub fn remove_entry(&mut self, m: &M) -> Option<(M, Coef)> {
        let c = self.remove(m)?;
        Some((m.clone(), c))
    }

    /// The coefficient of `m`, to change in place (its position stays).
    pub fn get_mut(&mut self, m: &M) -> Option<&mut Coef> {
        self.map.get_mut(m)
    }

    /// Every coefficient, to change in place.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Coef> {
        self.map.values_mut()
    }

    /// Keep the terms `f` accepts (`strip_zero` and friends).
    pub fn retain(&mut self, mut f: impl FnMut(&M, &mut Coef) -> bool) {
        self.map.retain(|m, c| f(m, c));
        if let Some(o) = &mut self.order {
            let map = &self.map;
            o.retain(|m| map.contains_key(m));
        }
    }

    pub fn clear(&mut self) {
        self.map.clear();
        if let Some(o) = &mut self.order {
            o.clear();
        }
    }

    /// `d[m] = d.get(m, 0) + c`, keeping a zero sum (callers strip later).
    pub fn accumulate(&mut self, dom: &Dom, m: M, c: Coef) {
        if self.order.is_none() {
            match self.map.entry(m) {
                Entry::Occupied(mut e) => {
                    let v = dom.add(e.get(), &c);
                    e.insert(v);
                }
                Entry::Vacant(e) => {
                    e.insert(c);
                }
            }
            return;
        }
        match self.map.get_mut(&m) {
            Some(slot) => *slot = dom.add(slot, &c),
            None => {
                self.insert(m, c);
            }
        }
    }

    /// `d[m] = d.get(m, 0) + c`, deleting the key when the sum is zero
    /// (`_iadd_monom`).
    pub fn iadd(&mut self, dom: &Dom, m: M, c: Coef) {
        if self.order.is_none() {
            match self.map.entry(m) {
                Entry::Occupied(mut e) => {
                    let v = dom.add(e.get(), &c);
                    if v.is_zero() {
                        e.remove();
                    } else {
                        e.insert(v);
                    }
                }
                Entry::Vacant(e) => {
                    if !c.is_zero() {
                        e.insert(c);
                    }
                }
            }
            return;
        }
        match self.map.get_mut(&m) {
            Some(slot) => {
                let v = dom.add(slot, &c);
                if v.is_zero() {
                    self.remove(&m);
                } else {
                    *slot = v;
                }
            }
            None => {
                if !c.is_zero() {
                    self.insert(m, c);
                }
            }
        }
    }

    /// The terms in SymPy's order, consuming the map.
    pub fn into_ordered_vec(self) -> Vec<(M, Coef)> {
        match self.order {
            Some(o) => {
                let mut map = self.map;
                o.into_iter()
                    .map(|m| {
                        let c = map.remove(&m).expect("ordered key");
                        (m, c)
                    })
                    .collect()
            }
            None => self.map.into_iter().collect(),
        }
    }

    /// Retain source storage order while selecting arithmetic for `dom`.
    pub fn retracked(mut self, dom: &Dom) -> TermMap<M> {
        if self.order.is_none() {
            self.order = Some(self.map.keys().cloned().collect());
        }
        self.ordered_arithmetic = !dom.is_exact();
        self
    }
}

pub enum InOrder<'a, M = Monom> {
    Tracked(std::slice::Iter<'a, M>, &'a BTreeMap<M, Coef>),
    Sorted(std::collections::btree_map::Iter<'a, M, Coef>),
}

impl<'a, M: Ord> Iterator for InOrder<'a, M> {
    type Item = (&'a M, &'a Coef);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            InOrder::Tracked(it, map) => it.next().map(|m| (m, &map[m])),
            InOrder::Sorted(it) => it.next(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            InOrder::Tracked(it, _) => it.size_hint(),
            InOrder::Sorted(it) => it.size_hint(),
        }
    }
}

impl<M: Ord> ExactSizeIterator for InOrder<'_, M> {}

impl<M> Deref for TermMap<M> {
    type Target = BTreeMap<M, Coef>;

    fn deref(&self) -> &BTreeMap<M, Coef> {
        &self.map
    }
}

impl<M: Ord> PartialEq for TermMap<M> {
    fn eq(&self, o: &TermMap<M>) -> bool {
        self.map == o.map
    }
}

impl<M: Ord> Eq for TermMap<M> {}

impl<M: Hash> Hash for TermMap<M> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.map.hash(h);
    }
}

/// Collecting builds an untracked (sorted) map; `SPoly` constructors
/// retrack it for the ring's domain.
impl<M: Ord> FromIterator<(M, Coef)> for TermMap<M> {
    fn from_iter<I: IntoIterator<Item = (M, Coef)>>(it: I) -> TermMap<M> {
        TermMap {
            map: it.into_iter().collect(),
            order: None,
            ordered_arithmetic: false,
        }
    }
}

impl<M> From<BTreeMap<M, Coef>> for TermMap<M> {
    fn from(map: BTreeMap<M, Coef>) -> TermMap<M> {
        TermMap {
            map,
            order: None,
            ordered_arithmetic: false,
        }
    }
}

impl<M> IntoIterator for TermMap<M> {
    type Item = (M, Coef);
    type IntoIter = std::collections::btree_map::IntoIter<M, Coef>;

    fn into_iter(self) -> Self::IntoIter {
        self.map.into_iter()
    }
}

impl<'a, M> IntoIterator for &'a TermMap<M> {
    type Item = (&'a M, &'a Coef);
    type IntoIter = std::collections::btree_map::Iter<'a, M, Coef>;

    fn into_iter(self) -> Self::IntoIter {
        self.map.iter()
    }
}

#[cfg(test)]
#[path = "termmap/source_order_tests.rs"]
mod source_order_tests;
