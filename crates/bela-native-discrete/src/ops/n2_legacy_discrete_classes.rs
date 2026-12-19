//! Original FSM legacy discovery slots; the models move with N6.
use crate::registry::{LegacyClass, RuntimeExtensions};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    legacy_classes: &[
        LegacyClass {
            order: 3,
            class: &crate::ops::combinatorics::fsm9::STATE_CLASS,
        },
        LegacyClass {
            order: 4,
            class: &crate::ops::combinatorics::fsm9::MACHINE_CLASS,
        },
    ],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
