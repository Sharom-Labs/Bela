//! Original legacy discovery slot; no class-order change.
use crate::registry::{LegacyClass, RuntimeExtensions};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    legacy_classes: &[LegacyClass {
        order: 1,
        class: &crate::ops::truss9::CLASS,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
