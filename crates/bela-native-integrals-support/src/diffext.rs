//! Existing mutable Risch tower ownership, retained without snapshotting.
//! The carrier erases the original Arc<Mutex<DiffExt>> itself, not a second
//! owner around it; cloning, poisoning recovery and lock ordering are unchanged.
use std::sync::{Arc, Mutex};
use bela_integrals::risch::DiffExt;
use bela_native_base::payload::{
    Attempt, CompareOp, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueProtocols,
};
use bela_native_base::{Result, Value};

pub type Tower = Arc<Mutex<DiffExt>>;
fn data(p: &Payload) -> &Mutex<DiffExt> {
    TOWER
        .borrow(p)
        .expect("differential extension descriptor/token pair")
}
fn text(p: &Payload, mode: Render) -> Result<String> {
    let de = data(p).lock().unwrap_or_else(|e| e.into_inner());
    Ok(match mode {
        Render::Str => de.str(&de.x.context()),
        Render::Repr => de.repr(&de.x.context()),
    })
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |_| "DifferentialExtension",
    class: |_| None,
    identity: |p| Some(data(p) as *const Mutex<DiffExt> as usize),
    c_kind: |_| 250,
    render: |p, _, mode| text(p, mode),
    to_expr: |_, _| Err(bela_core::Error::SympifyType("DifferentialExtension").into()),
    truth: Some(|_, _| Ok(true)),
    hash: None,
    compare: Some(|p, _, other, op| {
        if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
            return Ok(Attempt::Declined);
        }
        let Some(y) = TOWER.get(other) else {
            return Ok(Attempt::Handled(Value::Bool(matches!(op, CompareOp::Ne))));
        };
        let x = data(p);
        let equal = if std::ptr::eq(x, y) {
            true
        } else {
            // Snapshot one side at a time, as the old Value arm did. Never
            // hold both tower locks during reversed concurrent comparisons.
            let x = x.lock().unwrap_or_else(|e| e.into_inner()).clone();
            x == *y.lock().unwrap_or_else(|e| e.into_inner())
        };
        Ok(Attempt::Handled(Value::Bool(
            if matches!(op, CompareOp::Ne) {
                !equal
            } else {
                equal
            },
        )))
    }),
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};
pub static TOWER: PayloadType<Mutex<DiffExt>> = PayloadType::new(PayloadSpec {
    stream: None,
    legacy_type_name: |p| Some((p.descriptor().spec().protocols.type_name)(p)),
    legacy_mro: None,
    fallible_conversion: false,
    key: "integrals.risch.DifferentialExtension",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: text,
    debug: |_, f| f.write_str("<DifferentialExtension>"),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    // The old tower retained its kernel expressions, accepted the same native
    // calls in either context, and contained no runtime Value/Foreign roots.
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
});
pub fn value(tower: Tower) -> Value {
    TOWER.value(tower)
}
pub fn retain(value: &Value) -> Option<Tower> {
    TOWER.retain(value)
}
