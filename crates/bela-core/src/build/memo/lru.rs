//! Bounded cacheit storage. Computations run outside the caller's borrow.
use hashbrown::HashTable;
use std::collections::VecDeque;
use std::hash::{BuildHasher, Hash};

struct Slot<K, V> {
    hash: u64,
    /// The stamp of the latest access.
    seen: u64,
    key: K,
    value: V,
}

/// At most `LIMIT` entries, evicting the least recently used
/// (`functools.lru_cache`).
pub(crate) struct Lru<K, V, const LIMIT: usize = 1000> {
    entries: HashTable<Slot<K, V>>,
    /// Accesses as `(hash, stamp)`, oldest first. Stamps are unique, so an
    /// access is live while the entry with its hash has it as `seen`. The
    /// log holds no keys: an access costs no key copy.
    order: VecDeque<(u64, u64)>,
    clock: u64,
    retired: Vec<(K, V)>,
}

impl<K, V, const LIMIT: usize> Default for Lru<K, V, LIMIT> {
    fn default() -> Self {
        Self {
            entries: HashTable::new(),
            order: VecDeque::new(),
            clock: 0,
            retired: Vec::new(),
        }
    }
}

fn hash_of<Q: Hash + ?Sized>(q: &Q) -> u64 {
    crate::hash::MixBuildHasher::default().hash_one(q)
}

impl<K: Eq + Hash, V: Clone, const LIMIT: usize> Lru<K, V, LIMIT> {
    pub(crate) fn get<Q: Hash + hashbrown::Equivalent<K> + ?Sized>(
        &mut self,
        key: &Q,
    ) -> Option<V> {
        let hash = hash_of(key);
        // Like cacheit, the stored key stays, never an equal incoming key's
        // possibly different host objects.
        let slot = self
            .entries
            .find_mut(hash, |s| s.hash == hash && key.equivalent(&s.key))?;
        self.clock += 1;
        slot.seen = self.clock;
        let value = slot.value.clone();
        self.order.push_back((hash, self.clock));
        self.trim();
        Some(value)
    }

    /// Preserve entries installed by reentrant calls, like lru_cache.
    pub(crate) fn insert_if_absent(&mut self, key: K, value: V) {
        let hash = hash_of(&key);
        if self
            .entries
            .find(hash, |s| s.hash == hash && s.key == key)
            .is_some()
        {
            // Incoming host owners must also drop outside the borrow.
            self.retired.push((key, value));
            return;
        }
        self.clock += 1;
        self.order.push_back((hash, self.clock));
        let slot = Slot {
            hash,
            seen: self.clock,
            key,
            value,
        };
        self.entries.insert_unique(hash, slot, |s| s.hash);
        self.trim();
    }

    /// Drop retired owners only after releasing the caller's cache borrow.
    pub(crate) fn take_retired(&mut self) -> Vec<(K, V)> {
        std::mem::take(&mut self.retired)
    }

    /// Return a [`take_retired`](Self::take_retired) buffer once drained
    /// (outside the borrow), so later evictions reuse its allocation.
    pub(crate) fn recycle(&mut self, retired: Vec<(K, V)>) {
        debug_assert!(retired.is_empty());
        if self.retired.capacity() == 0 {
            self.retired = retired;
        }
    }

    fn trim(&mut self) {
        while self.entries.len() > LIMIT {
            let (hash, stamp) = self
                .order
                .pop_front()
                .expect("a cached entry has an access");
            if let Ok(entry) = self.entries.find_entry(hash, |s| s.seen == stamp) {
                let (slot, _) = entry.remove();
                self.retired.push((slot.key, slot.value));
            }
        }
        if self.order.len() > 4 * LIMIT {
            let entries = &self.entries;
            self.order
                .retain(|&(hash, stamp)| entries.find(hash, |s| s.seen == stamp).is_some());
        }
    }
}

#[cfg(test)]
#[path = "lru/tests.rs"]
mod tests;
