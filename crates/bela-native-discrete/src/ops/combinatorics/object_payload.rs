//! Native snapshots retain their old Arc and adapter value kinds.
use super::objects::Object;
use crate::payload::{Attempt, Exposure, Payload, PayloadSpec, PayloadType, ValueProtocols};
use crate::Value;

fn data(p: &Payload) -> &Object {
    OBJECT.borrow(p).expect("combinatorics descriptor/token pair")
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |p| data(p).class_name(),
    class: |_| None,
    // The previous NativeHost did not promise snapshot object identity.
    identity: |_| None,
    c_kind: |p| data(p).kind(),
    render: |p, _, _| data(p).py_str(),
    to_expr: |p, _| Err(bela_core::Error::SympifyType(data(p).class_name()).into()),
    truth: Some(|_, _| Ok(true)),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|p, _, name| data(p).attr(name).map(Attempt::Handled)),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};
pub static OBJECT: PayloadType<Object> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    stream: None,
    legacy_type_name: |p| Some(data(p).class_name()),
    key: "combinatorics.objects.snapshot",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: |p, _| data(p).py_str(),
    debug: |p, f| std::fmt::Debug::fmt(data(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |_, _| Ok(()),
    // Preserve Args::native_only's former typed-variant classification.
    runtime_free: |_| true,
    trace_unique: |_, _| false,
    clear_unique: None,
});
