//! Register series class behaviour and sequence-cache lifecycle.
#[allow(unused_imports)]
use crate::prelude::*;
// The peel rewrites external install_family calls to the new crate's install,
// which also installs its full PrintRules (without a kernel -> printing edge).
#[allow(unused_imports)]
use crate::*;

pub fn install_family() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::ext::register(crate::ext::families::SERIES, &super::family::SeriesFamily);
        bela_core::display::rules::register_family(
            crate::ext::families::SERIES,
            &super::display::SeriesDisplay,
        );
        crate::ext::lifecycle::register(&Lifecycle);
    });
}

struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        super::sequences::clear_caches();
    }
}
