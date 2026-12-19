//! Integrals' immutable carrier and mechanical snapshot capability.
use crate::registry::RuntimeExtensions;
use bela_native_integrals_support::{RULE, RULE_SNAPSHOT, SNAPSHOT};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    payloads: &[RULE.descriptor(), RULE_SNAPSHOT.descriptor(),
        bela_native_integrals_support::diffext::TOWER.descriptor()],
    capabilities: &[&SNAPSHOT],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
