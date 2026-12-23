//! The Python side of `factorint`: `factor_cache` and `print`.
//!
//! SymPy's own calls of `factorint` (from `totient`, `primitive_root`,
//! `is_primitive_root`, ...) all read and fill `factor_cache`. A binding
//! runs such a function inside [`with_hooks`], and every default
//! [`factorint`](super::factorint) call it makes on that thread goes
//! through those hooks.

use std::cell::RefCell;

use num_bigint::BigInt;

/// The Python side of `factorint`: `factor_cache` and `print`.
pub trait Hooks {
    /// `factor_cache.get(n)`.
    fn cache_get(&mut self, _n: &BigInt) -> Option<BigInt> {
        None
    }
    /// `factor_cache[n] = p`.
    fn cache_set(&mut self, _n: &BigInt, _p: &BigInt) {}
    /// `factor_cache.add(n, factors)`.
    fn cache_add(&mut self, _n: &BigInt, _factors: &[BigInt]) {}
    /// `print(line)` for the verbose trace.
    fn print(&mut self, _line: String) {}
    /// Whether to go on: a host asks its runtime for pending signals here,
    /// so that a long factorization answers Ctrl-C. A `false` stops the
    /// work, and the host reports its own interruption.
    fn keep_going(&mut self) -> bool {
        true
    }
}

/// Hooks without a cache or a trace.
pub struct NoHooks;
impl Hooks for NoHooks {}

thread_local! {
    static SCOPED: RefCell<Option<Box<dyn Hooks>>> = const { RefCell::new(None) };
}

/// Whether scoped `factorint` hooks are installed on this thread (a
/// parallel region then runs serially: the hooks are host callbacks).
pub fn scoped_hooks_installed() -> bool {
    SCOPED.with(|s| s.try_borrow().map_or(true, |s| s.is_some()))
}

/// Run `f` with `h` as the hooks of the default `factorint` calls it
/// makes on this thread.
pub fn with_hooks<T>(h: Box<dyn Hooks>, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Box<dyn Hooks>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0.take();
            SCOPED.with(|s| *s.borrow_mut() = prev);
        }
    }
    let _restore = Restore(SCOPED.with(|s| s.borrow_mut().replace(h)));
    f()
}

/// Call `f` with the scoped hooks, or none outside [`with_hooks`]. The
/// hooks are taken out while `f` runs, so a `factorint` that a hook
/// itself calls runs without them.
pub(super) fn scoped<T>(f: impl FnOnce(&mut dyn Hooks) -> T) -> T {
    match SCOPED.with(|s| s.borrow_mut().take()) {
        Some(mut h) => {
            let r = f(&mut *h);
            SCOPED.with(|s| {
                let mut s = s.borrow_mut();
                if s.is_none() {
                    *s = Some(h);
                }
            });
            r
        }
        None => f(&mut NoHooks),
    }
}
