//! The operation-owned pieces of polynomial value behavior. This table uses
//! the composed registry so importing the data layouts does not import ops.
use crate::payload::{Attempt, CopyMemo, CopyMode, Payload, Render};
use crate::{Ctx, NativeError, Result, Value, shared::SharedObject};
use bela_core::{Context, Error, Expr};
use bela_polys::{domain::PolyError, rings::PolyRing};
use std::{
    fmt,
    sync::{Arc, OnceLock},
};

pub type Attr = fn(&Payload, &Ctx<'_>, &str) -> Result<Attempt<Value>>;

pub struct Policy {
    pub mro: fn(&Payload) -> Vec<&'static str>,
    pub builtin_type_name: fn(&Payload) -> Option<&'static str>,
    pub type_name: fn(&Payload) -> &'static str,
    pub render: fn(&Payload, Render) -> Result<String>,
    pub debug: fn(&Payload, &mut fmt::Formatter<'_>) -> fmt::Result,
    pub to_expr: fn(&Payload) -> Option<Expr>,
    pub legacy_truth: fn(&Payload) -> Result<bool>,
    pub payload_hash: fn(&Payload, &Ctx<'_>) -> Result<i64>,
    pub domain_attribute: Attr,
    pub parent: fn(&Arc<PolyRing>, bool) -> Option<SharedObject>,
    pub perr: fn(PolyError) -> NativeError,
    pub domain: fn(&Ctx<'_>, &Value) -> Result<Option<bela_polys::domain::Dom>>,
}

pub const POLICY_KEY: &str = "polys.value.protocols";
fn policy() -> &'static Policy {
    static POLICY: OnceLock<&'static Policy> = OnceLock::new();
    POLICY.get_or_init(|| crate::registry::service(POLICY_KEY).expect("polynomial value policy"))
}

macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $result:ty;)*) => {$(
        pub(crate) fn $name($($arg: $ty),*) -> $result {
            (policy().$name)($($arg),*)
        }
    )*};
}
forward! {
    mro(payload: &Payload) -> Vec<&'static str>;
    builtin_type_name(payload: &Payload) -> Option<&'static str>;
    type_name(payload: &Payload) -> &'static str;
    render(payload: &Payload, mode: Render) -> Result<String>;
    debug(payload: &Payload, formatter: &mut fmt::Formatter<'_>) -> fmt::Result;
    to_expr(payload: &Payload) -> Option<Expr>;
    legacy_truth(payload: &Payload) -> Result<bool>;
    payload_hash(payload: &Payload, ctx: &Ctx<'_>) -> Result<i64>;
    domain_attribute(payload: &Payload, ctx: &Ctx<'_>, name: &str) -> Result<Attempt<Value>>;
    parent(ring: &Arc<PolyRing>, field: bool) -> Option<SharedObject>;
    perr(error: PolyError) -> NativeError;
}

pub(crate) fn poly_error(class: &str, message: String) -> NativeError {
    Error::Polynomial(format!("{class}: {message}")).into()
}

pub(crate) fn validate_context(_: &Payload, _: &Context) -> Result<()> {
    Ok(())
}

pub(crate) fn runtime_free(_: &Payload) -> bool {
    true
}

pub(crate) fn trace_unique(_: &Payload, _: &mut dyn FnMut(&Value) -> bool) -> bool {
    true
}

pub(crate) fn truth(payload: &Payload, _: &Ctx<'_>) -> Result<bool> {
    legacy_truth(payload)
}

// Immutable payloads keep their original storage under either copy mode.
pub(crate) fn copy(payload: &Payload, _: &Ctx<'_>, _: CopyMode, _: &mut CopyMemo) -> Result<Value> {
    Ok(crate::models::transport::value(payload))
}

/// Resolve both native domain values and their adapter-provided counterparts.
pub fn domain(ctx: &Ctx<'_>, input: &Value) -> Result<Option<bela_polys::domain::Dom>> {
    if let Some(domain) = crate::models::transport::domain(input) {
        return Ok(Some(domain.clone()));
    }
    (policy().domain)(ctx, input)
}
