//! Typed transport through immutable, explicitly selected owner descriptors.
use crate::payload::{Attempt, CapabilityRequest};
use crate::{Ctx, Host, Result, Value};
use std::sync::Arc;
pub fn query(c: &Ctx<'_>, key: &str, source: &Value, arguments: &[Value]) -> Result<Value> {
    query_host(c.core, c.host, key, source, arguments)
}
pub fn query_host<H: Host + ?Sized>(
    core: &bela_core::Context,
    host: &H,
    key: &str,
    source: &Value,
    arguments: &[Value],
) -> Result<Value> {
    let spec = crate::registry::capability(key)
        .unwrap_or_else(|| panic!("missing owner capability {key}"));
    match host.capability(core, source, CapabilityRequest { spec, arguments })? {
        Attempt::Handled(value) => Ok(value),
        Attempt::Declined => {
            Err(bela_core::Error::Unsupported(format!("owner capability {key} declined")).into())
        }
    }
}
pub fn data<T: Clone + Send + Sync + 'static>(c: &Ctx<'_>, key: &str, source: &Value) -> Result<T> {
    data_host::<T, _>(c.core, c.host, key, source)
}
pub fn data_host<T: Clone + Send + Sync + 'static, H: Host + ?Sized>(
    core: &bela_core::Context,
    host: &H,
    key: &str,
    source: &Value,
) -> Result<T> {
    let value = query_host(core, host, key, source, &[])?;
    let Value::Payload(p) = &value else {
        panic!("owner data transport {key}")
    };
    let descriptor = p.descriptor();
    Ok(Arc::unwrap_or_clone(
        descriptor.into_arc::<T>(value).expect("owner data schema"),
    ))
}
pub fn snapshot<T: Send + Sync + 'static>(key: &str, data: T) -> Value {
    crate::registry::payload(key)
        .expect("owner snapshot descriptor")
        .from_arc(Arc::new(data))
        .expect("owner snapshot schema")
}
pub fn native_construct(key: &str, source: Value, arguments: &[Value]) -> Value {
    let spec = crate::registry::capability(key).expect("owner constructor capability");
    match (spec.native)(&crate::protocols::native_ctx(), &source, arguments)
        .expect("native data construction")
    {
        Attempt::Handled(value) => value,
        Attempt::Declined => panic!("native owner constructor declined"),
    }
}
/// Result carriers opt in directly; never classify an expression or traverse
/// storage merely to replace the former cheap result-variant check.
#[inline]
pub fn native_result(value: &Value) -> bool {
    matches!(value, Value::Payload(payload)
        if payload.descriptor().spec().protocols.flags
            .contains(crate::payload::ValueFlags::NATIVE_RESULT))
}
pub fn boolean_host<H: Host + ?Sized>(host: &H, key: &str, source: &Value) -> bool {
    matches!(
        query_host(bela_core::Context::global(), host, key, source, &[]),
        Ok(Value::Bool(true))
    )
}
