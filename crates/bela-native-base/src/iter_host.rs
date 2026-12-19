//! The host of a lazy sequence's step.
//!
//! A [`Value::Iter`](crate::Value::Iter) is drawn after the operation that
//! made it has returned, so its `next` function has no [`Ctx`]. Some of
//! SymPy's generators still need the host while they run (`divisors(n,
//! generator=True)` reads `bool(proper)` and fills `factor_cache` at the
//! first `next()`, as SymPy's generator body does). The adapters draw an
//! item inside [`with_iter_host`], and such a `next` function reaches the
//! drawing adapter's host through [`iter_ctx`] (the native host when no
//! adapter set one).

use std::cell::Cell;

use bela_core::Context;

use crate::context::{Ctx, Host, NativeHost};

thread_local! {
    static HOST: Cell<Option<*const (dyn Host + 'static)>> = const { Cell::new(None) };
}

/// Whether a lazy sequence's host is installed on this thread (a parallel
/// region then runs serially, see [`crate::par`]).
pub fn installed() -> bool {
    HOST.with(Cell::get).is_some()
}

/// Run `f` (drawing an item of a lazy sequence) with `host` as the host
/// of [`iter_ctx`].
pub fn with_iter_host<T>(host: &dyn Host, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<*const (dyn Host + 'static)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            HOST.with(|h| h.set(self.0));
        }
    }
    // SAFETY: the pointer is only dereferenced by `iter_ctx` while `f`
    // runs, and `host` outlives this call; the lifetime is erased only to
    // store it in the thread-local.
    let ptr: *const (dyn Host + 'static) = unsafe {
        std::mem::transmute::<*const (dyn Host + '_), *const (dyn Host + 'static)>(
            host as *const dyn Host,
        )
    };
    let _restore = Restore(HOST.with(|h| h.replace(Some(ptr))));
    f()
}

/// `f` with a context over the host drawing the current item (see
/// [`with_iter_host`]) and the global engine context.
pub fn iter_ctx<T>(f: impl FnOnce(&Ctx<'_>) -> T) -> T {
    let core = Context::global();
    match HOST.with(Cell::get) {
        // SAFETY: set by `with_iter_host`, whose `host` is alive while its
        // closure (the caller of this function) runs.
        Some(ptr) => f(&Ctx::new(core, unsafe { &*ptr })),
        None => f(&Ctx::new(core, &NativeHost)),
    }
}
