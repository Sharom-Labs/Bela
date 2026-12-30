//! Basic.sort_key and Expr.sort_key have separate equality-keyed cacheit
//! LRUs. Per-node storage alone misses equal Subs' visible representatives.
use super::Key;
use crate::build::memo::{Lru, Setting};
use crate::expr::{Expr, Node};
use std::cell::RefCell;

type Cache = Lru<(Setting, Expr, super::SortKeyCall), Key>;
/// The keys found since an error is waiting to be raised.
type Unkept = std::collections::HashMap<(Expr, super::SortKeyCall), Key>;
thread_local! {
    static UNKEPT: RefCell<Option<Unkept>> = const { RefCell::new(None) };
    static KEYS: [RefCell<Cache>; 2] = std::array::from_fn(|_| RefCell::default());
}

/// [`key`] while an error waits to be raised, or with an object that may change:
/// nothing may be remembered for later, but each level asks for the keys below it more than once, so without
/// any memory a nested expression takes exponential time.
fn unkept(e: &Expr, call: super::SortKeyCall, f: impl FnOnce() -> Key) -> Key {
    let outermost = UNKEPT.with_borrow_mut(|keys| {
        if keys.is_some() {
            false
        } else {
            *keys = Some(Unkept::new());
            true
        }
    });
    let _retire = crate::unwind::OnDrop(|| {
        if outermost {
            drop(UNKEPT.take());
        }
    });
    let key = (e.clone(), call);
    let known = UNKEPT.with(|keys| {
        keys.borrow()
            .as_ref()
            .and_then(|keys| keys.get(&key).cloned())
    });
    if let Some(known) = known {
        return known;
    }
    let result = f();
    UNKEPT.with(|keys| {
        keys.borrow_mut()
            .get_or_insert_default()
            .insert(key, result.clone());
    });
    result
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
    if !crate::recursion::can_enter() {
        return f();
    }
    if e.has_impure_opaque() {
        return unkept(e, call, f);
    }
    let Some(stamp) = crate::build::func::eval_stamp() else {
        return unkept(e, call, f);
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
    drop(UNKEPT.with(|keys| keys.borrow_mut().take()));
    KEYS.with(|keys| {
        for cache in keys {
            let old = std::mem::take(&mut *cache.borrow_mut());
            drop(old);
        }
    });
}
