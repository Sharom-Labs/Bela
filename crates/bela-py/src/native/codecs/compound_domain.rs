//! Mechanical domain-view encoding; ownership policy stays with the owner.
use super::PyCodec;
use bela_native::ops::polys::compound_domain_owned::DOMAIN;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: DOMAIN.descriptor(),
    encode: |host, _, value| {
        crate::polys::domains::wrap_compound(
            host.python(),
            DOMAIN.get(&value).expect("compound domain codec token"),
        )
        .map(pyo3::Bound::unbind)
    },
};
