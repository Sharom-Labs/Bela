//! Registration of the geometry subsystem with the kernel's extension
//! points: the family of its classes, their printer rules and the
//! lifecycle of its warnings.
#[allow(unused_imports)]
use crate::prelude::*;

/// Register the geometry subsystem's hooks (idempotent and cheap: the
/// bindings call it at start-up, and geometry calls it before building an
/// entity or issuing a warning).
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::ext::register(crate::ext::families::GEOM, &super::family::GeomFamily);
        super::print::install();
        crate::ext::lifecycle::register(&Lifecycle);
    });
}

/// Geometry's per-thread warnings, which the caller of the operation raises.
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn channels_pending(&self) -> bool {
        super::warnings_pending()
    }

    fn clear_channels(&self) {
        let _ = super::take_warnings();
    }
}
