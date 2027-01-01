//! The results of earlier attempts: the methods of one integral, and a user who
//! asks again, have the same integrand.

use std::cell::RefCell;
use std::collections::HashMap;

use super::field::{Refusal, WORK};
use super::{Expr, Obstruction};

/// Entries kept before all are dropped.
const ENTRIES: usize = 1000;

type Found = Result<Obstruction, Refusal>;

thread_local! {
    /// The result for an integrand and its variable, with the limit on work.
    static KNOWN: RefCell<HashMap<(Expr, Expr), (u64, Found)>> = RefCell::new(HashMap::new());
}

pub(crate) fn clear() {
    let old = KNOWN.take();
    drop(old);
}

/// The result of `find` with the given `limit`, kept from an earlier call where
/// that one allowed as much work or didn't need it.
pub(super) fn known(f: &Expr, x: &Expr, limit: u64, find: impl FnOnce() -> Found) -> Found {
    let key = (f.clone(), x.clone());
    let hit = KNOWN.with_borrow(|known| known.get(&key).cloned());
    if let Some((tried, found)) = hit
        && (found != Err(WORK) || tried >= limit)
    {
        return found;
    }
    let found = find();
    // The limit of a caller can be lower, and ends the attempt earlier.
    if found != Err(WORK) || !bela_par::work::is_limited() {
        KNOWN.with_borrow_mut(|known| {
            if known.len() >= ENTRIES {
                known.clear();
            }
            known.insert(key, (limit, found.clone()));
        });
    }
    found
}
