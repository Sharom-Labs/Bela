//! Legacy Risch snapshot representation; no new public registration group.
use crate::registry::RuntimeExtensions;
use crate::runtime_object::Repr;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

static POLYMATRIX: Repr = Repr {
    class: super::risch_values::MATRIX_CLASS,
    repr: |object| Ok(bela_core::Context::global()
        .pm_repr(&super::risch_values::decode_matrix(object)?)),
};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    snapshot_reprs: &[&POLYMATRIX],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
