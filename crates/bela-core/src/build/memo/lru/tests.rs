use super::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

#[derive(Clone)]
struct Key {
    id: u8,
    _owner: Rc<Owner>,
}
impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Key {}
impl Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.id.hash(h);
    }
}
struct Owner {
    cache: Weak<RefCell<Lru<Key, u8, 1>>>,
    drops: Rc<Cell<u8>>,
}
impl Drop for Owner {
    fn drop(&mut self) {
        if let Some(cache) = self.cache.upgrade() {
            assert!(
                cache.try_borrow_mut().is_ok(),
                "host owners drop outside the cache borrow"
            );
        }
        self.drops.set(self.drops.get() + 1);
    }
}

#[test]
fn retire_host_keys_before_dropping_them() {
    let cache = Rc::new(RefCell::new(Lru::default()));
    let drops = Rc::new(Cell::new(0));
    let key = |id| Key {
        id,
        _owner: Rc::new(Owner {
            cache: Rc::downgrade(&cache),
            drops: drops.clone(),
        }),
    };
    cache.borrow_mut().insert_if_absent(key(0), 0);
    let retired = {
        let mut cache = cache.borrow_mut();
        cache.insert_if_absent(key(1), 1);
        cache.take_retired()
    };
    assert_eq!(drops.get(), 0);
    drop(retired);
    assert_eq!(drops.get(), 1);
    let old = std::mem::take(&mut *cache.borrow_mut());
    drop(old);
    assert_eq!(drops.get(), 2);
}

#[test]
fn equal_incoming_keys_retire_and_hits_keep_the_stored_owner() {
    let cache = Rc::new(RefCell::new(Lru::default()));
    let drops = Rc::new(Cell::new(0));
    let key = || Key {
        id: 0,
        _owner: Rc::new(Owner {
            cache: Rc::downgrade(&cache),
            drops: drops.clone(),
        }),
    };
    cache.borrow_mut().insert_if_absent(key(), 0);
    let retired = {
        let mut cache = cache.borrow_mut();
        cache.insert_if_absent(key(), 1);
        cache.take_retired()
    };
    assert_eq!(drops.get(), 0);
    drop(retired);
    assert_eq!(drops.get(), 1);
    let probe = key();
    assert_eq!(cache.borrow_mut().get(&probe), Some(0));
    drop(probe);
    // Access order must retain the stored key, not this equal probe.
    assert_eq!(drops.get(), 2);
    let old = std::mem::take(&mut *cache.borrow_mut());
    drop(old);
    assert_eq!(drops.get(), 3);
}
