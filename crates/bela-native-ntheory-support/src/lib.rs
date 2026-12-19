//! N7 state owners and transport codecs, independent of operation discovery.
pub mod sieve;

fn runtime_free(value: &bela_native_base::Value) -> bool {
    match value {
        bela_native_base::Value::Foreign(_) => false,
        bela_native_base::Value::Payload(p) => (p.descriptor().spec().runtime_free)(p),
        bela_native_base::Value::Shared(o) => o.owner_facts().is_none_or(|f| (f.runtime_free)(o)),
        bela_native_base::Value::List(v)
        | bela_native_base::Value::Tuple(v)
        | bela_native_base::Value::Set(v)
        | bela_native_base::Value::FrozenSet(v) => v.iter().all(runtime_free),
        bela_native_base::Value::Dict(v) => {
            v.iter().all(|(k, v)| runtime_free(k) && runtime_free(v))
        }
        _ => true,
    }
}

pub mod random;

pub mod factor_hooks;
pub mod factor_scope;
pub mod primitive_source;
pub mod random_defaults;
