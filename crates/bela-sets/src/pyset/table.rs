//! CPython 3.14's `set`/`frozenset` hash table (`Objects/setobject.c`),
//! replayed operation for operation, so a set built through any history of
//! `add`, `discard`, `update`, `copy` and `union` iterates in the order the
//! interpreter's would: the table size, the dummy slots left by deletions
//! (`set_add_entry` refills the last dummy on the probe path), the resize
//! thresholds and `set_merge`'s copy and clean-insertion paths.
//!
//! The elements carry their Python hashes; equal elements must have equal
//! hashes (as Python's objects do).
#[allow(unused_imports)]
use crate::prelude::*;

const LINEAR_PROBES: usize = 9;
const PERTURB_SHIFT: u32 = 5;
const MINSIZE: usize = 8;
/// The hash stored in a dummy slot (`-1`).
const DUMMY: u64 = u64::MAX;

#[derive(Clone, Debug)]
enum Slot<T> {
    Empty,
    Dummy,
    Active(u64, T),
}

/// A CPython `set` (or `frozenset`) of `T`s with known hashes.
#[derive(Clone, Debug)]
pub struct PySet<T> {
    table: Vec<Slot<T>>,
    fill: usize,
    used: usize,
    /// `set.pop`'s search finger (`so->finger`).
    finger: usize,
}

impl<T: Clone + PartialEq> Default for PySet<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Python's `hash(n)` of a machine integer.
pub fn int_hash(n: i64) -> u64 {
    if n == -1 { (-2i64) as u64 } else { n as u64 }
}

fn shuffle_bits(h: u64) -> u64 {
    ((h ^ 89869747) ^ (h << 16)).wrapping_mul(3644798167)
}

fn insert_clean<T>(table: &mut [Slot<T>], v: T, hash: u64) {
    let mask = table.len() - 1;
    let mut perturb = hash;
    let mut i = (hash as usize) & mask;
    loop {
        if matches!(table[i], Slot::Empty) {
            table[i] = Slot::Active(hash, v);
            return;
        }
        if i + LINEAR_PROBES <= mask {
            for j in 1..=LINEAR_PROBES {
                if matches!(table[i + j], Slot::Empty) {
                    table[i + j] = Slot::Active(hash, v);
                    return;
                }
            }
        }
        perturb >>= PERTURB_SHIFT;
        i = (i
            .wrapping_mul(5)
            .wrapping_add(1)
            .wrapping_add(perturb as usize))
            & mask;
    }
}

fn empty_table<T>(n: usize) -> Vec<Slot<T>> {
    let mut t = Vec::with_capacity(n);
    t.resize_with(n, || Slot::Empty);
    t
}

impl<T: Clone + PartialEq> PySet<T> {
    /// `set()`.
    pub fn new() -> Self {
        PySet {
            table: empty_table(MINSIZE),
            fill: 0,
            used: 0,
            finger: 0,
        }
    }

    /// `set(iterable)` (or `frozenset(iterable)`) of a non-set iterable:
    /// each item added in order.
    pub fn from_items(items: impl IntoIterator<Item = (T, u64)>) -> Self {
        let mut s = Self::new();
        for (v, h) in items {
            s.add(v, h);
        }
        s
    }

    pub fn len(&self) -> usize {
        self.used
    }

    pub fn is_empty(&self) -> bool {
        self.used == 0
    }

    fn mask(&self) -> usize {
        self.table.len() - 1
    }

    /// The items in iteration order.
    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        self.table.iter().filter_map(|s| match s {
            Slot::Active(_, v) => Some(v),
            _ => None,
        })
    }

    /// The items with their hashes, in iteration order.
    pub fn iter_hashed(&self) -> impl Iterator<Item = (u64, &T)> + '_ {
        self.table.iter().filter_map(|s| match s {
            Slot::Active(h, v) => Some((*h, v)),
            _ => None,
        })
    }

    /// `set_lookkey`: the slot holding `v`, if any.
    fn find(&self, v: &T, hash: u64) -> Option<usize> {
        let mask = self.mask();
        let mut perturb = hash;
        let mut i = (hash as usize) & mask;
        loop {
            let mut probes = if i + LINEAR_PROBES <= mask {
                LINEAR_PROBES
            } else {
                0
            };
            let mut j = i;
            loop {
                match &self.table[j] {
                    Slot::Empty => return None,
                    Slot::Active(h, x) if *h == hash && x == v => return Some(j),
                    _ => {}
                }
                if probes == 0 {
                    break;
                }
                probes -= 1;
                j += 1;
            }
            perturb >>= PERTURB_SHIFT;
            i = (i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(perturb as usize))
                & mask;
        }
    }

    /// `v in s`.
    pub fn contains(&self, v: &T, hash: u64) -> bool {
        self.find(v, hash).is_some()
    }

    /// `set_add_entry`.
    pub fn add(&mut self, v: T, hash: u64) {
        let mask = self.mask();
        let mut perturb = hash;
        let mut i = (hash as usize) & mask;
        let mut freeslot = None;
        let unused = 'search: loop {
            let mut probes = if i + LINEAR_PROBES <= mask {
                LINEAR_PROBES
            } else {
                0
            };
            let mut j = i;
            loop {
                match &self.table[j] {
                    Slot::Empty => break 'search j,
                    Slot::Active(h, x) if *h == hash && *x == v => return,
                    Slot::Dummy => freeslot = Some(j),
                    _ => {}
                }
                if probes == 0 {
                    break;
                }
                probes -= 1;
                j += 1;
            }
            perturb >>= PERTURB_SHIFT;
            i = (i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(perturb as usize))
                & mask;
        };
        if let Some(f) = freeslot {
            self.table[f] = Slot::Active(hash, v);
            self.used += 1;
            return;
        }
        self.table[unused] = Slot::Active(hash, v);
        self.fill += 1;
        self.used += 1;
        if self.fill * 5 < mask * 3 {
            return;
        }
        let minused = if self.used > 50000 {
            self.used * 2
        } else {
            self.used * 4
        };
        self.resize(minused);
    }

    /// `set_discard_entry`: whether `v` was present.
    pub fn discard(&mut self, v: &T, hash: u64) -> bool {
        match self.find(v, hash) {
            Some(j) => {
                self.table[j] = Slot::Dummy;
                self.used -= 1;
                true
            }
            None => false,
        }
    }

    /// `set_table_resize`.
    fn resize(&mut self, minused: usize) {
        let mut newsize = MINSIZE;
        while newsize <= minused {
            newsize <<= 1;
        }
        if newsize == MINSIZE && self.table.len() == MINSIZE && self.fill == self.used {
            return;
        }
        let old = std::mem::replace(&mut self.table, empty_table(newsize));
        self.fill = self.used;
        for s in old {
            if let Slot::Active(h, v) = s {
                insert_clean(&mut self.table, v, h);
            }
        }
    }

    /// `set_merge` (`s.update(other)`, `s |= other` for a set `other`).
    pub fn merge(&mut self, other: &PySet<T>) {
        if other.used == 0 {
            return;
        }
        if (self.fill + other.used) * 5 >= self.mask() * 3 {
            self.resize((self.used + other.used) * 2);
        }
        if self.fill == 0 && self.mask() == other.mask() && other.fill == other.used {
            self.table.clone_from(&other.table);
            self.fill = other.fill;
            self.used = other.used;
            return;
        }
        if self.fill == 0 {
            self.fill = other.used;
            self.used = other.used;
            for (h, v) in other.iter_hashed() {
                insert_clean(&mut self.table, v.clone(), h);
            }
            return;
        }
        for (h, v) in other.iter_hashed() {
            self.add(v.clone(), h);
        }
    }

    /// `set(s)`, `s.copy()`, `frozenset(s)` of a set `s`.
    pub fn copy(&self) -> Self {
        let mut c = Self::new();
        c.merge(self);
        c
    }

    /// `s.union(other)` (and `s | other`).
    pub fn union(&self, other: &PySet<T>) -> Self {
        let mut c = self.copy();
        c.merge(other);
        c
    }

    /// The table size (iterators scan positions `0..table_len()`).
    pub fn table_len(&self) -> usize {
        self.table.len()
    }

    /// The active entry at or after table position `from` (`setiter_iternext`).
    pub fn next_from(&self, from: usize) -> Option<(usize, &T)> {
        (from..self.table.len()).find_map(|i| match &self.table[i] {
            Slot::Active(_, v) => Some((i, v)),
            _ => None,
        })
    }

    /// `set.pop()`: the first active entry from the search finger, wrapping
    /// around; it leaves a dummy and moves the finger past it.
    pub fn pop(&mut self) -> Option<T> {
        if self.used == 0 {
            return None;
        }
        let mask = self.mask();
        let mut i = self.finger & mask;
        while !matches!(self.table[i], Slot::Active(..)) {
            i += 1;
            if i > mask {
                i = 0;
            }
        }
        let Slot::Active(_, v) = std::mem::replace(&mut self.table[i], Slot::Dummy) else {
            unreachable!("an active entry")
        };
        self.used -= 1;
        self.finger = i + 1;
        Some(v)
    }

    /// `set.clear()` (`set_clear_internal`): a fresh minimal table.
    pub fn clear(&mut self) {
        self.table = empty_table(MINSIZE);
        self.fill = 0;
        self.used = 0;
    }

    /// `frozenset.__hash__` of these items (independent of their order).
    pub fn frozenset_hash(&self) -> u64 {
        let mut hash = 0u64;
        for (h, _) in self.iter_hashed() {
            hash ^= shuffle_bits(h);
        }
        hash ^= (self.used as u64 + 1).wrapping_mul(1927868237);
        hash ^= (hash >> 11) ^ (hash >> 25);
        hash = hash.wrapping_mul(69069).wrapping_add(907133923);
        if hash == DUMMY { 590923713 } else { hash }
    }

    /// Set equality (`==` of two sets or frozensets).
    pub fn set_eq(&self, other: &PySet<T>) -> bool {
        self.used == other.used && self.iter_hashed().all(|(h, v)| other.contains(v, h))
    }
}

#[cfg(test)]
#[path = "table/tests.rs"]
mod tests;
