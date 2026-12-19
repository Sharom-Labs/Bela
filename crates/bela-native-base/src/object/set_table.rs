//! Neutral builtin-set storage protocol. Concrete table replay belongs to its owner.
use super::set::Key;
use std::any::Any;
use std::sync::OnceLock;

pub trait Backend: Any + Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn clone_table(&self) -> Box<dyn Backend>;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool;
    fn iter(&self) -> Box<dyn Iterator<Item = &Key> + '_>;
    fn iter_hashed(&self) -> Box<dyn Iterator<Item = (u64, &Key)> + '_>;
    fn contains(&self, value: &Key, hash: u64) -> bool;
    fn add(&mut self, value: Key, hash: u64);
    fn discard(&mut self, value: &Key, hash: u64) -> bool;
    fn merge(&mut self, other: &dyn Backend);
    fn copy(&self) -> Box<dyn Backend>;
    fn union(&self, other: &dyn Backend) -> Box<dyn Backend>;
    fn table_len(&self) -> usize;
    fn next_from(&self, from: usize) -> Option<(usize, &Key)>;
    fn pop(&mut self) -> Option<Key>;
    fn clear(&mut self);
    fn frozenset_hash(&self) -> u64;
    fn set_eq(&self, other: &dyn Backend) -> bool;
}
pub struct Factory {
    pub new: fn() -> Table,
    pub from_items: fn(&mut dyn Iterator<Item = (Key, u64)>) -> Table,
}
fn factory() -> &'static Factory {
    static FACTORY: OnceLock<&'static Factory> = OnceLock::new();
    FACTORY.get_or_init(|| {
        crate::registry::service("runtime.set-table/v1").expect("builtin set table owner installed")
    })
}
pub struct Table(pub Box<dyn Backend>);
impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}
impl Clone for Table {
    fn clone(&self) -> Self {
        Self(self.0.clone_table())
    }
}
impl Table {
    pub fn new() -> Self {
        (factory().new)()
    }
    pub fn from_items(items: impl IntoIterator<Item = (Key, u64)>) -> Self {
        (factory().from_items)(&mut items.into_iter())
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &Key> + '_ {
        self.0.iter()
    }
    pub fn iter_hashed(&self) -> impl Iterator<Item = (u64, &Key)> + '_ {
        self.0.iter_hashed()
    }
    pub fn contains(&self, value: &Key, hash: u64) -> bool {
        self.0.contains(value, hash)
    }
    pub fn add(&mut self, value: Key, hash: u64) {
        self.0.add(value, hash)
    }
    pub fn discard(&mut self, value: &Key, hash: u64) -> bool {
        self.0.discard(value, hash)
    }
    pub fn merge(&mut self, other: &Self) {
        self.0.merge(&*other.0)
    }
    pub fn copy(&self) -> Self {
        Self(self.0.copy())
    }
    pub fn union(&self, other: &Self) -> Self {
        Self(self.0.union(&*other.0))
    }
    pub fn table_len(&self) -> usize {
        self.0.table_len()
    }
    pub fn next_from(&self, from: usize) -> Option<(usize, &Key)> {
        self.0.next_from(from)
    }
    pub fn pop(&mut self) -> Option<Key> {
        self.0.pop()
    }
    pub fn clear(&mut self) {
        self.0.clear()
    }
    pub fn frozenset_hash(&self) -> u64 {
        self.0.frozenset_hash()
    }
    pub fn set_eq(&self, other: &Self) -> bool {
        self.0.set_eq(&*other.0)
    }
}
