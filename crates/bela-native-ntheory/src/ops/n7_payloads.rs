//! N7 owned payloads; no operations or class-order contributions.
use crate::registry::RuntimeExtensions;
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    services: &[&bela_native_ntheory_support::random_defaults::SERVICE],
    stream_services: Some(&bela_native_ntheory_support::random::SERVICES),
    payloads: &[
        bela_native_ntheory_support::sieve::SIEVE.descriptor(),
        bela_native_ntheory_support::random::STREAM.descriptor(),
    ],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
