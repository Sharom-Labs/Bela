//! Original legacy discovery slot; the class/model moves with N7.
use crate::registry::{LegacyClass, RuntimeExtensions};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    legacy_classes: &[LegacyClass {
        order: 0,
        class: &crate::ops::ntheory::factor_cache::CLASS,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
