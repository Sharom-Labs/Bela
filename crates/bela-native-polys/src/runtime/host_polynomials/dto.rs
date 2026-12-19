//! Internal typed Host request packets; never a public adapter result.
use crate::payload::{Exposure, PayloadSpec, PayloadType, ValueFlags, ValueProtocols};
use crate::{Result, Value};
use bela_polys::{
    densebasic::Dmp,
    domain::{Coef, Dom},
};

fn internal<T>() -> Result<T> {
    Err(bela_core::Error::Unsupported("internal polynomial host-service packet".into()).into())
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::EMPTY,
    type_name: |_| "internal polynomial service data",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 0,
    render: |_, _, _| internal(),
    to_expr: |_, _| internal(),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};
macro_rules! packet {
    ($name:ident, $type:ty, $key:literal) => {
        pub static $name: PayloadType<$type> = PayloadType::new(PayloadSpec {
            legacy_mro: None,
            fallible_conversion: false,
            stream: None,
            legacy_type_name: |_| None,
            key: $key,
            exposure: Exposure::SnapshotOnly,
            protocols: &PROTOCOLS,
            legacy_render: |_, _| internal(),
            debug: |_, f| f.write_str("<internal polynomial service data>"),
            legacy_expr: |_| None,
            legacy_truth: None,
            context: |_, _| Ok(()),
            runtime_free: |_| true,
            trace_unique: |_, _| true,
            clear_unique: None,
        });
    };
}
packet!(DOMAINCOEF, (Dom, Coef), "polys.host.dto.domain_coefficient");
packet!(COEF, Coef, "polys.host.dto.coefficient");
packet!(
    DENSEFRACTION,
    (Dmp, Dmp, Dom),
    "polys.host.dto.dense_fraction"
);
packet!(
    ROOTINTERVAL,
    bela_polys_roots::RootInterval,
    "polys.host.dto.root_interval"
);
