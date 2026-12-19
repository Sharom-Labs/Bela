//! Opt-in host purity. Purity permits memoization, not execution without a host lock.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::{Context, Expr};

pub const MARKER: &str = "__bela_pure__";

type EvalKey = (crate::build::memo::Setting, Expr, u64, Vec<Expr>);
thread_local! {
    static HITS: Cell<u64> = const { Cell::new(0) };
    static EVAL: RefCell<HashMap<EvalKey, Option<Expr>>> = RefCell::new(HashMap::new());
    static VERIFYING: Cell<bool> = const { Cell::new(false) };
}

/// Current-thread diagnostic counter for printing, walks and callback memos.
pub fn cache_hits(reset: bool) -> u64 {
    if reset { HITS.replace(0) } else { HITS.get() }
}
pub fn hit() {
    HITS.set(HITS.get().saturating_add(1));
}
pub fn verifying() -> bool {
    VERIFYING.get()
}
pub fn debug() -> bool {
    !verifying() && std::env::var_os("BELA_PURE_DEBUG").is_some_and(|v| v == "1")
}
/// Disable nested memos during verification, restoring even on unwinding.
pub fn verify<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            VERIFYING.set(self.0);
        }
    }
    let _restore = Restore(VERIFYING.replace(true));
    f()
}
pub fn mismatch() -> crate::Error {
    crate::Error::InvalidArgument(
        "a hook declared pure returned different results for the same inputs (BELA_PURE_DEBUG)"
            .into(),
    )
}
pub fn check<T: PartialEq>(cached: &T, fresh: &T) {
    if cached != fresh {
        crate::defer_error(mismatch());
    }
}
#[cfg(test)]
#[path = "pure/tests.rs"]
mod tests;

pub(crate) fn clear() {
    let old = EVAL.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(old);
}
pub(crate) fn eval(
    c: &Context,
    id: u64,
    args: &[Expr],
    f: impl FnOnce() -> Option<Expr>,
) -> Option<Expr> {
    if verifying() {
        return f();
    }
    let Some(stamp) = crate::build::func::eval_stamp() else {
        return f();
    };
    // The zero holds the context alive even for a nullary hook returning None.
    let key = (
        crate::build::memo::Setting::of(c),
        c.zero(),
        id,
        args.to_vec(),
    );
    let cached = EVAL.with(|m| m.borrow().get(&key).cloned());
    if let Some(cached) = cached {
        hit();
        if debug() {
            check(&cached, &verify(f));
        }
        return cached;
    }
    let dummies = crate::expr::dummy_count();
    let result = f();
    if crate::build::func::eval_stamp() == Some(stamp)
        && crate::expr::dummy_count() == dummies
        && result.as_ref().is_none_or(|r| c.owns(r))
    {
        EVAL.with(|m| {
            let old = if m.borrow().len() >= 1024 {
                Some(std::mem::take(&mut *m.borrow_mut()))
            } else {
                None
            };
            drop(old);
            let old = m.borrow_mut().insert(key, result.clone());
            drop(old);
        });
    }
    result
}
