//! Read-only transport of the legacy private Poly representation. This token
//! is a transient snapshot, never a public Poly value or an engine-side class.
use crate::payload::{
    Attempt, CapabilityRequest, CapabilitySpec, CopyMemo, CopyMode, Exposure, Payload, PayloadSpec,
    PayloadType, Render, ValueProtocols,
};
use crate::{Ctx, Result, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::poly::Poly;

/// Canonical C-side Poly/PurePoly construction through the existing table.
pub fn native_construct(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    keywords: Vec<(String, Value)>,
) -> Result<Value> {
    let mut values = vec![Value::Class(name.into())];
    values.extend(args);
    crate::ops::polys::nf_module9::table_call(
        c,
        &crate::ops::polys::poly_new::POLY_NEW,
        values,
        keywords,
    )
}

fn text(_: &Payload, _: Render) -> Result<String> {
    Ok("<private polynomial snapshot>".into())
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |_| "PrivatePolySnapshot",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 0,
    render: |p, _, mode| text(p, mode),
    to_expr: |_, _| Err(Error::Type("internal polynomial snapshot".into()).into()),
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
    copy: |p: &Payload, _: &Ctx<'_>, _: CopyMode, _: &mut CopyMemo| Ok(Value::Payload(p.clone())),
};
pub static POLY: PayloadType<Poly> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    stream: None,
    legacy_type_name: |p| Some((p.descriptor().spec().protocols.type_name)(p)),
    key: "polys.po4.PrivatePolySnapshot",
    exposure: Exposure::SnapshotOnly,
    protocols: &PROTOCOLS,
    legacy_render: text,
    debug: |_, f| f.write_str("PrivatePolySnapshot"),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
});
pub static SNAPSHOT: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.private_poly_snapshot",
    native: |_, value, _| {
        Ok(if POLY.get(value).is_some() {
            Attempt::Handled(value.clone())
        } else {
            Attempt::Declined
        })
    },
};
/// Existing C expression-parser Poly nodes use the canonical owned Poly view.
/// Runtime values remain untouched so their descriptors and method overrides run.
pub fn public_value(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if !c.host.exports_containers()
        && matches!(&value, Value::Expr(_))
        && let Some((poly, pure)) = c.poly_of(&value)?
    {
        return Ok(Value::Poly(Arc::new(crate::value::PolyValue {
            poly,
            pure,
        })));
    }
    Ok(value)
}

pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Arc<Poly>> {
    if let Some(poly) = POLY.retain(value) {
        return Ok(poly);
    }
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &SNAPSHOT,
            arguments: &[],
        },
    )? {
        Attempt::Handled(value) => POLY
            .retain(&value)
            .ok_or_else(|| Error::Type("invalid polynomial snapshot reply".into()).into()),
        Attempt::Declined => Err(Error::Type("expected private Poly representation".into()).into()),
    }
}
