//! Mechanical rule tree conversion, preserving the existing public classes.
use super::{PyCapability, PyCodec};
use bela_native::payload::Attempt;
use bela_native_integrals_support::{RULE, RULE_SNAPSHOT};
pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: RULE.descriptor(),
    encode: |host, _, value| {
        crate::integrals::manual::rule_to_py(
            host.python(),
            RULE.get(&value).expect("manual rule codec token"),
        )
        .map(pyo3::Bound::unbind)
    },
};
pub(super) static SNAPSHOT: PyCapability = PyCapability {
    capability: &bela_native_integrals_support::SNAPSHOT,
    decode: |_, _, object, _| {
        crate::integrals::manual::native_of(object)
            .map(|rule| Attempt::Handled(RULE_SNAPSHOT.value(std::sync::Arc::new(rule))))
            .map_err(crate::native::host::py_err)
    },
};
