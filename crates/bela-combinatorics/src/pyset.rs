//! CPython's `set` layout, for algorithms whose results depend on the
//! order a Python set iterates in (`next(iter(s))`, `s.pop()`, a list
//! built from a set). Keys carry their Python hash: a small non-negative
//! int hashes to itself, a tuple of ints as [`tuple_hash`].
//!
//! The table follows `Objects/setobject.c`: open addressing with linear
//! probes then perturbation, dummies left by removals, and the resize
//! policy of `add`, `difference_update` and the set constructors.

const MINSIZE: usize = 8;
const LINEAR_PROBES: usize = 9;
const PERTURB_SHIFT: u32 = 5;

#[derive(Clone, Debug)]
enum Slot<K> {
    Empty,
    Dummy,
    Full(i64, K),
}

#[derive(Clone, Debug)]
pub struct PySet<K> {
    table: Vec<Slot<K>>,
    fill: usize,
    used: usize,
    finger: usize,
}

/// The hash of a Python tuple of ints (CPython's xxHash-based
/// `tuplehash`, 64-bit).
pub fn tuple_hash(items: impl ExactSizeIterator<Item = i64>) -> i64 {
    const P1: u64 = 11400714785074694791;
    const P2: u64 = 14029467366897019727;
    const P5: u64 = 2870177450012600261;
    let len = items.len() as u64;
    let mut acc = P5;
    for h in items {
        acc = acc.wrapping_add((h as u64).wrapping_mul(P2));
        acc = acc.rotate_left(31);
        acc = acc.wrapping_mul(P1);
    }
    acc = acc.wrapping_add(len ^ (P5 ^ 3527539));
    if acc == u64::MAX {
        return 1546275796;
    }
    acc as i64
}

/// The hash of a Python int that fits an `i64`.
pub fn int_hash(i: i64) -> i64 {
    const MODULUS: i64 = (1 << 61) - 1;
    let h = if i >= 0 {
        i % MODULUS
    } else {
        -((-i) % MODULUS)
    };
    if h == -1 { -2 } else { h }
}

impl<K: Clone + PartialEq> Default for PySet<K> {
    fn default() -> Self {
        PySet::new()
    }
}

impl<K: Clone + PartialEq> PySet<K> {
    pub fn new() -> PySet<K> {
        PySet {
            table: vec![Slot::Empty; MINSIZE],
            fill: 0,
            used: 0,
            finger: 0,
        }
    }

    /// `set(iterable)`: the keys added in order.
    pub fn from_keys(keys: impl IntoIterator<Item = (i64, K)>) -> PySet<K> {
        let mut s = PySet::new();
        for (h, k) in keys {
            s.add(h, k);
        }
        s
    }

    fn mask(&self) -> usize {
        self.table.len() - 1
    }

    pub fn len(&self) -> usize {
        self.used
    }

    pub fn is_empty(&self) -> bool {
        self.used == 0
    }

    /// The slot holding `key`, if present.
    fn find(&self, hash: i64, key: &K) -> Option<usize> {
        let mask = self.mask();
        let mut perturb = hash as u64;
        let mut i = (hash as u64 as usize) & mask;
        loop {
            let probes = if i + LINEAR_PROBES <= mask {
                LINEAR_PROBES
            } else {
                0
            };
            for j in i..=i + probes {
                match &self.table[j] {
                    Slot::Empty => return None,
                    Slot::Full(h, k) if *h == hash && k == key => return Some(j),
                    _ => {}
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

    pub fn contains(&self, hash: i64, key: &K) -> bool {
        self.find(hash, key).is_some()
    }

    /// `set.add`.
    pub fn add(&mut self, hash: i64, key: K) {
        let mask = self.mask();
        let mut perturb = hash as u64;
        let mut i = (hash as u64 as usize) & mask;
        let mut freeslot: Option<usize> = None;
        let found_unused;
        'outer: loop {
            let probes = if i + LINEAR_PROBES <= mask {
                LINEAR_PROBES
            } else {
                0
            };
            for j in i..=i + probes {
                match &self.table[j] {
                    Slot::Empty => {
                        found_unused = j;
                        break 'outer;
                    }
                    Slot::Full(h, k) => {
                        if *h == hash && *k == key {
                            return;
                        }
                    }
                    // `set_add_entry` (3.14) keeps the last dummy on the
                    // probe path, not the first.
                    Slot::Dummy => freeslot = Some(j),
                }
            }
            perturb >>= PERTURB_SHIFT;
            i = (i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(perturb as usize))
                & mask;
        }
        if let Some(f) = freeslot {
            self.table[f] = Slot::Full(hash, key);
            self.used += 1;
            return;
        }
        self.table[found_unused] = Slot::Full(hash, key);
        self.fill += 1;
        self.used += 1;
        if self.fill * 5 >= mask * 3 {
            let minused = if self.used > 50000 {
                self.used * 2
            } else {
                self.used * 4
            };
            self.resize(minused);
        }
    }

    #[allow(clippy::needless_range_loop)]
    fn insert_clean(table: &mut [Slot<K>], hash: i64, key: K) {
        let mask = table.len() - 1;
        let mut perturb = hash as u64;
        let mut i = (hash as u64 as usize) & mask;
        loop {
            if matches!(table[i], Slot::Empty) {
                table[i] = Slot::Full(hash, key);
                return;
            }
            if i + LINEAR_PROBES <= mask {
                for j in i + 1..=i + LINEAR_PROBES {
                    if matches!(table[j], Slot::Empty) {
                        table[j] = Slot::Full(hash, key);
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

    fn resize(&mut self, minused: usize) {
        let mut newsize = MINSIZE;
        while newsize <= minused {
            newsize <<= 1;
        }
        // `set_table_resize`: a small table without dummies stays as it is.
        if newsize == MINSIZE && self.table.len() == MINSIZE && self.fill == self.used {
            return;
        }
        let old = std::mem::replace(&mut self.table, vec![Slot::Empty; newsize]);
        for slot in old {
            if let Slot::Full(h, k) = slot {
                Self::insert_clean(&mut self.table, h, k);
            }
        }
        self.fill = self.used;
    }

    /// `set.discard`; whether the key was present.
    pub fn discard(&mut self, hash: i64, key: &K) -> bool {
        match self.find(hash, key) {
            Some(j) => {
                self.table[j] = Slot::Dummy;
                self.used -= 1;
                true
            }
            None => false,
        }
    }

    /// `set.pop`.
    pub fn pop(&mut self) -> Option<K> {
        if self.used == 0 {
            return None;
        }
        let n = self.table.len();
        let mut j = self.finger & self.mask();
        while !matches!(self.table[j], Slot::Full(..)) {
            j = (j + 1) % n;
        }
        let Slot::Full(_, k) = std::mem::replace(&mut self.table[j], Slot::Dummy) else {
            unreachable!()
        };
        self.used -= 1;
        self.finger = j + 1;
        Some(k)
    }

    /// The keys with their hashes in iteration order.
    pub fn entries(&self) -> impl Iterator<Item = (i64, &K)> {
        self.table.iter().filter_map(|s| match s {
            Slot::Full(h, k) => Some((*h, k)),
            _ => None,
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &K> {
        self.entries().map(|e| e.1)
    }

    /// `set(self)`, a copy (`set_merge` into an empty set).
    pub fn copy(&self) -> PySet<K> {
        let mut s = PySet::new();
        s.merge(self);
        s
    }

    /// `self |= other` (`set_merge`).
    pub fn merge(&mut self, other: &PySet<K>) {
        if other.used == 0 {
            return;
        }
        if (self.fill + other.used) * 5 >= self.mask() * 3 {
            self.resize((self.used + other.used) * 2);
        }
        if self.fill == 0 && self.mask() == other.mask() && other.fill == other.used {
            self.table = other.table.clone();
            self.fill = other.fill;
            self.used = other.used;
            return;
        }
        if self.fill == 0 {
            self.fill = other.used;
            self.used = other.used;
            for (h, k) in other.entries() {
                Self::insert_clean(&mut self.table, h, k.clone());
            }
            return;
        }
        for (h, k) in other.entries() {
            self.add(h, k.clone());
        }
    }

    /// `set(d)` of a dict's keys (in its order): `set_update_dict` resizes
    /// once for all of them before adding.
    pub fn from_dict_keys(keys: impl ExactSizeIterator<Item = (i64, K)>) -> PySet<K> {
        let mut s = PySet::new();
        let n = keys.len();
        if (s.fill + n) * 5 >= s.mask() * 3 {
            s.resize((s.used + n) * 2);
        }
        for (h, k) in keys {
            s.add(h, k);
        }
        s
    }

    /// `self & other` (`set_intersection` with a set): the smaller set's
    /// keys (`other` when the sizes tie) that the other contains, added
    /// to a new set in its iteration order.
    pub fn intersection(&self, other: &PySet<K>) -> PySet<K> {
        let (big, small) = if other.used > self.used {
            (other, self)
        } else {
            (self, other)
        };
        let mut r = PySet::new();
        for (h, k) in small.entries() {
            if big.contains(h, k) {
                r.add(h, k.clone());
            }
        }
        r
    }

    /// `self -= other` (`set_difference_update` with a set).
    pub fn difference_update(&mut self, other: &PySet<K>) {
        for (h, k) in other.entries() {
            if let Some(j) = self.find(h, k) {
                self.table[j] = Slot::Dummy;
                self.used -= 1;
            }
        }
        if self.fill - self.used <= self.mask() / 4 {
            return;
        }
        let minused = if self.used > 50000 {
            self.used * 2
        } else {
            self.used * 4
        };
        self.resize(minused);
    }

    /// `self - other` (`set_difference` with a set).
    pub fn difference(&self, other: &PySet<K>) -> PySet<K> {
        if (self.used >> 2) > other.used {
            let mut r = self.copy();
            r.difference_update(other);
            return r;
        }
        let mut r = PySet::new();
        for (h, k) in self.entries() {
            if !other.contains(h, k) {
                r.add(h, k.clone());
            }
        }
        r
    }
}

/// A set of small non-negative ints.
pub type IntSet = PySet<usize>;

impl PySet<usize> {
    pub fn from_ints(keys: impl IntoIterator<Item = usize>) -> IntSet {
        PySet::from_keys(keys.into_iter().map(|k| (k as i64, k)))
    }

    pub fn add_int(&mut self, k: usize) {
        self.add(k as i64, k)
    }

    pub fn has(&self, k: usize) -> bool {
        self.contains(k as i64, &k)
    }

    pub fn remove_int(&mut self, k: usize) -> bool {
        self.discard(k as i64, &k)
    }

    pub fn to_vec(&self) -> Vec<usize> {
        self.iter().copied().collect()
    }
}

static PERM_NAME_HASH: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Set the Python hash of the string `"Permutation"` (it depends on
/// `PYTHONHASHSEED`), which SymPy's permutation hashes start with.
pub fn set_perm_name_hash(h: i64) {
    PERM_NAME_HASH.store(h, std::sync::atomic::Ordering::Relaxed);
}

/// The Python hash of a SymPy `Permutation` with array form `af`:
/// `hash(("Permutation",) + tuple(af))`.
pub fn perm_hash(af: &[usize]) -> i64 {
    let h0 = PERM_NAME_HASH.load(std::sync::atomic::Ordering::Relaxed);
    let items: Vec<i64> = std::iter::once(h0)
        .chain(af.iter().map(|&x| int_hash(x as i64)))
        .collect();
    tuple_hash(items.into_iter())
}

/// A Python set of permutations, built in order.
pub fn perm_set(perms: impl IntoIterator<Item = Vec<usize>>) -> PySet<Vec<usize>> {
    PySet::from_keys(perms.into_iter().map(|p| (perm_hash(&p), p)))
}

#[cfg(test)]
#[path = "pyset/tests.rs"]
mod tests;
