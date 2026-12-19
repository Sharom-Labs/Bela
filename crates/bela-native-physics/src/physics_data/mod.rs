//! Physics layout policy above neutral retained builtin-container storage.
use crate::Result;
use bela_core::Error;
pub use bela_native_base::owned_data::*;

/// Contract A1 table: the same functions the legacy arms call.
pub static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "physics_data",
    repr: Some(|object, _| py_repr(&typed(object)?)),
    len: Some(|object, c| c.host.sequence_len(&read(&typed(object)?)?)),
    iter: Some(|object, _| bela_native_base::owned_data::iter(object)),
    mapping_iter: Some(|object, _, projection| {
        bela_native_base::owned_data::mapping_iter(object, projection)
    }),
    ..crate::protocols::Protocols::EMPTY
};

fn typed(object: &crate::shared::SharedObject) -> Result<State> {
    object
        .typed::<Container>()
        .ok_or_else(|| Error::Type("expected physics container data".into()).into())
}

pub static POLICY: Policy = Policy {
    list: "PhysicsList",
    dict: "PhysicsDict",
    tuple: "PhysicsTuple",
    protocols: &PROTOCOLS,
};
