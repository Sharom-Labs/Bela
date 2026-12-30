//! A memo for the functions SymPy decorates with `@cacheit` here
//! (`Order.__new__`, `Order.contains`, `as_leading_term` and the Gruntz
//! `limitinf`, `mrv_leadterm` and `sign`): the same calls recur many times
//! within one series or limit. Only successful results are kept, as
//! `cacheit` does, and only when nothing cut them short.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;

use crate::error::Result;
use crate::expr::Expr;

/// What is memoized: the function and its arguments (`None` for an
/// absent optional argument).
pub(crate) type Key = (u8, Vec<Option<Expr>>);

#[derive(Clone)]
pub(crate) enum Val {
    Expr(Expr),
    Bool(Option<bool>),
    Pair(Expr, Expr),
}

/// Entries kept before the memo is cleared.
const LIMIT: usize = 20_000;

type Map = std::collections::HashMap<Key, Val, std::hash::BuildHasherDefault<KeyHasher>>;

thread_local! {
    static MEMO: RefCell<Map> = RefCell::new(Map::default());
}

/// Hashes keys through the expressions' structural hashes.
#[derive(Default)]
pub(crate) struct KeyHasher(u64);

impl std::hash::Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = self.0.rotate_left(5) ^ u64::from(*b);
            self.0 = self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }

    fn write_u8(&mut self, v: u8) {
        self.write_u64(u64::from(v));
    }
}

/// `f()`, memoized under `key`.
pub(crate) fn memo(mut key: Key, f: impl FnOnce() -> Result<Val>) -> Result<Val> {
    // A fixed-parameter germ may not be uniform in an integration/sum
    // parameter. Keep ALL dependent caches (including leading terms/Order)
    // apart, not just the local branch selector's own memo.
    debug_assert!(key.0 < 128);
    if super::local_minmax::bound_scope_active() {
        key.0 |= 128;
    }
    if let Some(v) = MEMO.with(|m| m.borrow().get(&key).cloned()) {
        return Ok(v);
    }
    // Not kept when something cut the computation short (an interrupt, a
    // deadline, a work budget, the recursion or nesting limit).
    let stamp = bela_core::build::func::eval_stamp();
    let v = super::evaluation_result(f()).map_err(crate::Error::through_cacheit)?;
    if stamp.is_none() || bela_core::build::func::eval_stamp() != stamp {
        return Ok(v);
    }
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= LIMIT {
            m.clear();
        }
        m.insert(key, v.clone());
    });
    Ok(v)
}

/// Empty the memo (SymPy's `clear_cache` for these functions).
pub fn clear_cache() {
    MEMO.with(|m| m.borrow_mut().clear());
    super::auxiliary::clear();
    crate::build::clear_memos();
}

/// Empty this thread's memo only (a pool worker after a parallel region).
pub(crate) fn clear_thread_memo() {
    MEMO.with(|m| m.borrow_mut().clear());
}
