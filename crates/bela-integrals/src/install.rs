//! Registration of the integration subsystem with the kernel.

#[allow(unused_imports)]
use crate::prelude::*;

/// Register the integration subsystem with the kernel: `Integral.doit`
/// (`bela_core::integration::doit`) and the memos `clear_cache` empties.
/// Idempotent; the bindings call it at start-up, and `integral_doit` and
/// the memoized meijerint tables call it too.
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::integration::register_doit(|c, e, hints| c.integral_doit(e, hints));
        crate::ext::lifecycle::register(&Lifecycle);
    });
}

/// The integration memos, emptied with the kernel's thread memos.
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        super::meijer::clear_memo();
    }
}
