//! Concrete CPython table replay, supplied through the runtime storage protocol.
use crate::object::set::Key;
use crate::object::set_table::{Backend, Factory, Table};
use std::any::Any;
use bela_sets::pyset::PySet;
struct Owned(PySet<Key>);
fn own(table: PySet<Key>) -> Box<dyn Backend> {
    Box::new(Owned(table))
}
fn peer(other: &dyn Backend) -> &PySet<Key> {
    // Selected by this table's storage protocol, never a global classifier.
    &other
        .as_any()
        .downcast_ref::<Owned>()
        .expect("matching set table schema")
        .0
}
impl Backend for Owned {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn clone_table(&self) -> Box<dyn Backend> {
        own(self.0.clone())
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    fn iter(&self) -> Box<dyn Iterator<Item = &Key> + '_> {
        Box::new(self.0.iter())
    }
    fn iter_hashed(&self) -> Box<dyn Iterator<Item = (u64, &Key)> + '_> {
        Box::new(self.0.iter_hashed())
    }
    fn contains(&self, value: &Key, hash: u64) -> bool {
        self.0.contains(value, hash)
    }
    fn add(&mut self, value: Key, hash: u64) {
        self.0.add(value, hash)
    }
    fn discard(&mut self, value: &Key, hash: u64) -> bool {
        self.0.discard(value, hash)
    }
    fn merge(&mut self, other: &dyn Backend) {
        self.0.merge(peer(other))
    }
    fn copy(&self) -> Box<dyn Backend> {
        own(self.0.copy())
    }
    fn union(&self, other: &dyn Backend) -> Box<dyn Backend> {
        own(self.0.union(peer(other)))
    }
    fn table_len(&self) -> usize {
        self.0.table_len()
    }
    fn next_from(&self, from: usize) -> Option<(usize, &Key)> {
        self.0.next_from(from)
    }
    fn pop(&mut self) -> Option<Key> {
        self.0.pop()
    }
    fn clear(&mut self) {
        self.0.clear()
    }
    fn frozenset_hash(&self) -> u64 {
        self.0.frozenset_hash()
    }
    fn set_eq(&self, other: &dyn Backend) -> bool {
        self.0.set_eq(peer(other))
    }
}
static FACTORY: Factory = Factory {
    new: || Table(own(PySet::new())),
    from_items: |items| Table(own(PySet::from_items(items))),
};
static SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.set-table/v1",
    value: &FACTORY,
};
static EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSION, }
