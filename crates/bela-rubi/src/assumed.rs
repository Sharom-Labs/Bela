//! What the rules took to be nonzero: a guard `NeQ[u, 0]` holds for a `u` with
//! parameters as soon as `u` is not identically zero, so the answer may be
//! undefined or wrong at the parameter values where `u` vanishes.
use bela_core::Expr;
use std::cell::RefCell;

/// More assumptions than this are not kept.
const KEPT: usize = 64;

thread_local! {
    static ASSUMED: RefCell<Option<Vec<Expr>>> = const { RefCell::new(None) };
}

/// Record that `e` was taken to be nonzero.
pub(crate) fn note(e: &Expr) {
    if e.is_number() {
        return;
    }
    ASSUMED.with_borrow_mut(|kept| {
        if let Some(kept) = kept
            && kept.len() < KEPT
            && !kept.contains(e)
        {
            kept.push(e.clone());
        }
    });
}

/// The result of `f` and what the rules assumed meanwhile.
pub(crate) fn recording<T>(f: impl FnOnce() -> T) -> (T, Vec<Expr>) {
    struct Restore(Option<Vec<Expr>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ASSUMED.set(self.0.take());
        }
    }
    let _restore = Restore(ASSUMED.replace(Some(vec![])));
    let result = f();
    (result, ASSUMED.take().unwrap_or_default())
}
