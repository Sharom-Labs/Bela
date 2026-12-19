//! Explicit-matrix storage/protocol policy shared by operation owners and
//! adapters. No operation table or second mutable matrix model lives here.
//! The support layer avoids a matrices/core-ops operation dependency cycle.
pub mod bridge;
pub mod comparison;
pub mod errors;
pub mod expressions;
pub mod formula_callback;
pub mod host;
pub mod indexing;
pub mod matrix_support;
pub mod parallel;
pub mod snapshots;
pub use host::{MatrixHost, MatrixItems};
pub mod render;
pub mod storage;
pub mod values;
pub use values::{MatrixClass, get, of};

use bela_native_base::registry::{RuntimeExtensions, SharedProtocolRoute};

pub static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    services: &[&comparison::SERVICE],
    item_routes: &[bela_native_base::registry::ItemRoute {
        key: "matrix.retained-item",
        native: indexing::retained_item,
    }],
    expression_routes: expressions::ROUTES,
    legacy_routes: &[bridge::LEGACY],
    payloads: &[
        values::MATRIX.descriptor(),
        snapshots::SNAPSHOT.descriptor(),
        snapshots::DIMENSIONS.descriptor(),
        snapshots::ITEMS.descriptor(),
        snapshots::CELLS.descriptor(),
    ],
    capabilities: host::CAPABILITIES,
    error_rules: &[errors::RULE],
    shared_protocols: &[SharedProtocolRoute {
        storage_type: || {
            std::any::TypeId::of::<std::sync::Mutex<bela_core::matrix_data::MatrixStorage>>()
        },
        protocols: &storage::MATRIX,
    }],
    ..RuntimeExtensions::EMPTY
};
