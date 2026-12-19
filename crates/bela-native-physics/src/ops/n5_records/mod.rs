//! Owner-selected record schemas and legacy builtin-container layouts.
use crate::registry::RuntimeExtensions;
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    record_schemas: crate::record::schemas::SCHEMAS,
    owned_containers: &[&crate::physics_data::POLICY],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
