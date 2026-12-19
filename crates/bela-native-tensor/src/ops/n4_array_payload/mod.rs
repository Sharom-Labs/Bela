//! Immutable owner metadata only; no new public operations or classes.
use crate::registry::{ExprSelector, ExpressionRoute, RuntimeExtensions};
use bela_native_tensor_support::owner;
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    legacy_expression_reprs: &[
        (bela_tensor::tens::TensClass::TensorIndexType.head(), |e| {
            Ok(bela_tensor::tens::name(e))
        }),
    ],
    payloads: &[owner::ARRAY.descriptor()],
    capabilities: &[
        &owner::SNAPSHOT,
        &owner::CELLS,
        &owner::FROM_CELLS,
        &owner::PACK_SNAPSHOT,
    ],
    expression_routes: &[
        ExpressionRoute {
            selector: ExprSelector::OpaqueShape {
                name: "ImmutableDenseNDimArray",
                arity: 2,
            },
            priority: 0,
            protocols: &owner::EXPR_PROTOCOLS,
            worker_safe: |_| true,
            import: None,
            legacy_get_attr: None,
            legacy_render: None,
        },
        ExpressionRoute {
            selector: ExprSelector::OpaqueShape {
                name: "ImmutableSparseNDimArray",
                arity: 2,
            },
            priority: 0,
            protocols: &owner::EXPR_PROTOCOLS,
            worker_safe: |_| true,
            import: None,
            legacy_get_attr: None,
            legacy_render: None,
        },
    ],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
