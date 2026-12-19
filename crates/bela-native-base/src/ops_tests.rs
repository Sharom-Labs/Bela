use super::Op;
include!(concat!(env!("OUT_DIR"), "/registered_ops_for_tests.rs"));

// No sentinel, dummy descriptor or hidden test-only operation provider.
const _: () = assert!(GROUPS.is_empty());
static ARRAY: [&Op; 0] = [];

include!(concat!(
    env!("OUT_DIR"),
    "/registered_runtime_extensions_for_tests.rs"
));
static REGISTRY: crate::registry::NativeRegistry = crate::registry::NativeRegistry {
    operations: &ARRAY,
    extensions: EXTENSIONS,
    runtime_object_repr_groups: &[],
};
#[unsafe(export_name = "bela_native_op_table")]
static TABLE: &crate::registry::NativeRegistry = &REGISTRY;
