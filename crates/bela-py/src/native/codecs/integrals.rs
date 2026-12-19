//! Existing Risch carrier encoding selected by its native descriptor.
use super::PyCodec;
use pyo3::prelude::*;
use bela_native_integrals_support::diffext;

pub(super) static TOWER: PyCodec = PyCodec {
    descriptor: diffext::TOWER.descriptor(),
    encode: |host, _, value| {
        let inner = diffext::retain(&value).expect("selected tower codec");
        Ok(
            Bound::new(host.python(), crate::integrals::de::PyDE { inner })?
                .into_any()
                .unbind(),
        )
    },
};

pub(super) fn legacy_exception(
    module: &str,
    class: &str,
    args: &[bela_native::Value],
) -> Option<PyErr> {
    (module == "sympy.integrals.risch"
        && class == "NonElementaryIntegralException"
        && args.is_empty())
    .then(|| crate::integrals::NonElementaryIntegralException::new_err(()))
}
