//! Basic.sort_key and Expr.sort_key have separate equality-keyed cacheit
//! LRUs. Per-node storage alone misses equal Subs' visible representatives.
use super::Key;
use crate::build::memo::{Lru, Setting};
use crate::expr::{Expr, Node};
use std::cell::RefCell;

type Cache = Lru<(Setting, Expr, super::SortKeyCall), Key>;
thread_local! {
    static KEYS: [RefCell<Cache>; 2] = std::array::from_fn(|_| RefCell::default());
}

pub(super) fn key(e: &Expr, call: super::SortKeyCall, f: impl FnOnce() -> Key) -> Key {
    // Leaf keys contain only semantic-invariant data (name or number),
    // so the node's fast storage needs no representative-sharing LRU.
    if matches!(
        e.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_) | Node::Str(_)
    ) {
        return e.sort_key_cached(f);
    }
    if e.has_impure_opaque() || !crate::recursion::can_enter() {
        return f();
    }
    let Some(stamp) = crate::build::func::eval_stamp() else {
        return f();
    };
    let group = usize::from(crate::build::logic::is_expr(e));
    let key = (Setting::of(&e.context()), e.clone(), call);
    // A hit only stamps an access: nothing is evicted or retired.
    if let Some(hit) = KEYS.with(|keys| keys[group].borrow_mut().get(&key)) {
        return hit;
    }
    let result = f();
    if crate::build::func::eval_stamp() == Some(stamp) {
        let mut retired = KEYS.with(|keys| {
            let mut cache = keys[group].borrow_mut();
            cache.insert_if_absent(key, result.clone());
            cache.take_retired()
        });
        if retired.capacity() != 0 {
            retired.clear();
            KEYS.with(|keys| keys[group].borrow_mut().recycle(retired));
        }
    }
    result
}

pub(crate) fn clear() {
    KEYS.with(|keys| {
        for cache in keys {
            let old = std::mem::take(&mut *cache.borrow_mut());
            drop(old);
        }
    });
}
