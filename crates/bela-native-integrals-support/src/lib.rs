//! Typed integral ownership/codecs; no operation implementations or adapter API.

// prep-N13: retain the existing mutable tower and shared conversion helpers.
pub mod codecs;
pub mod diffext;

/// Typed callback metadata for an adapter to decode at installation, before an
/// owner switches a fast producer. The callback remains strongly typed when
/// invoked; Rule is never erased or projected through Expr to invoke it.
pub struct ManualEvalPlan {
    pub compute: fn(&bela_core::Context, &Rule) -> bela_core::Result<bela_core::Expr>,
}
use std::sync::Arc;
pub use bela_integrals::manual::Rule;
use bela_native_base::payload::{
    Attempt, CapabilityRequest, CapabilitySpec, CopyMemo, CopyMode, Exposure, Payload, PayloadSpec,
    PayloadType, Render, ValueProtocols,
};
use bela_native_base::{Ctx, Result, Value};

fn data(p: &Payload) -> &Rule {
    RULE.borrow(p)
        .or_else(|| RULE_SNAPSHOT.borrow(p))
        .expect("rule descriptor/token pair")
}
fn text(p: &Payload, _: Render) -> Result<String> {
    Ok(data(p).repr_with(&|e| e.to_string()))
}
fn debug(p: &Payload, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    std::fmt::Debug::fmt(data(p), f)
}
fn copy(p: &Payload, _: &Ctx<'_>, _: CopyMode, _: &mut CopyMemo) -> Result<Value> {
    Ok(Value::Payload(p.clone()))
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |p| data(p).name(),
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 150,
    render: |p, _, mode| text(p, mode),
    to_expr: |p, _| Err(bela_core::Error::SympifyType(data(p).name()).into()),
    truth: Some(|_, _| Ok(true)),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy,
};
const fn spec(key: &'static str, exposure: Exposure) -> PayloadSpec {
    PayloadSpec {
        stream: None,
        legacy_type_name: |p| Some(data(p).name()),
        legacy_mro: None,
        fallible_conversion: false,
        key,
        exposure,
        protocols: &PROTOCOLS,
        legacy_render: text,
        debug,
        legacy_expr: |_| None,
        legacy_truth: Some(|_| Ok(true)),
        context: |_, _| Ok(()),
        // Rule is an immutable tree of kernel Expr/Rule fields, not Values or
        // runtime views; retain the original Arc and kernel context ownership.
        runtime_free: |_| true,
        trace_unique: |_, _| true,
        clear_unique: None,
    }
}
pub static RULE: PayloadType<Rule> =
    PayloadType::new(spec("integrals.manual.Rule", Exposure::Public));
pub static RULE_SNAPSHOT: PayloadType<Rule> = PayloadType::new(spec(
    "integrals.manual.RuleSnapshot",
    Exposure::SnapshotOnly,
));

pub fn value(rule: Arc<Rule>) -> Value {
    RULE.value(rule)
}
pub fn get(value: &Value) -> Option<&Rule> {
    RULE.get(value).or_else(|| RULE_SNAPSHOT.get(value))
}
pub static SNAPSHOT: CapabilitySpec = CapabilitySpec {
    key: "integrals.manual.rule_snapshot",
    native: |_, value, _| {
        Ok(if get(value).is_some() {
            Attempt::Handled(value.clone())
        } else {
            Attempt::Declined
        })
    },
};
pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<Rule>>> {
    if let Some(rule) = RULE.retain(value).or_else(|| RULE_SNAPSHOT.retain(value)) {
        return Ok(Some(rule));
    }
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &SNAPSHOT,
            arguments: &[],
        },
    )? {
        Attempt::Declined => Ok(None),
        Attempt::Handled(value) => RULE_SNAPSHOT
            .retain(&value)
            .or_else(|| RULE.retain(&value))
            .map(Some)
            .ok_or_else(|| {
                bela_core::Error::Type("invalid manual rule capability reply".into()).into()
            }),
    }
}

pub use bela_native_matrix_support::{MatrixClass, MatrixHost};
