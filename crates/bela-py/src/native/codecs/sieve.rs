//! N7 Sieve transport; the Python wrapper retains the same owner Arc.
use super::PyCodec;
pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: bela_native_ntheory_support::sieve::SIEVE.descriptor(),
    encode: |host, _, value| {
        crate::ntheory::sieve::PySieve::wrap(
            host.python(),
            bela_native_ntheory_support::sieve::share(&value).expect("sieve codec token"),
        )
        .map(pyo3::Bound::unbind)
    },
};
