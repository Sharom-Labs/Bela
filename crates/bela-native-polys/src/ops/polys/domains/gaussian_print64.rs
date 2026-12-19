//! Gaussian source printing over ordinary, live attributes.
//! Scaffolded with just new-op --class GaussianElement.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static GAUSSIANELEMENT_DUNDER_REPR: Op = Op::method(
    "GaussianElement.__repr__",
    "sympy.polys.domains.gaussiandomains.GaussianElement.__repr__",
    "GaussianElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
pub static GAUSSIANELEMENT_DUNDER_STR: Op = Op::method(
    "GaussianElement.__str__",
    "sympy.polys.domains.gaussiandomains.GaussianElement.__str__",
    "GaussianElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    string,
)
.borrow_objects();
pub fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let parent = attr::get(c, &this, "_parent")?;
    let rep = attr::get(c, &parent, "rep")?;
    let rep = c.host.to_str(&rep)?;
    let x = attr::get(c, &this, "x")?;
    let x = c.host.to_str(&x)?;
    let y = attr::get(c, &this, "y")?;
    let y = c.host.to_str(&y)?;
    Ok(Value::str(&format!("{rep}({x}, {y})")))
}
pub fn string(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(
        c,
        "sympy.polys.domains.gaussiandomains",
        "str",
        Value::Builtin("str"),
    )?;
    let this = a.value(0);
    let parent = attr::get(c, &this, "_parent")?;
    let expression = attr::call(c, &parent, "to_sympy", vec![this])?;
    if matches!(function, Value::Builtin("str")) {
        Ok(Value::str(&c.host.to_str(&expression)?))
    } else {
        base::construct(c, &function, vec![expression], vec![])
    }
}
pub fn parent(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    match crate::elements::element_of(c, value)? {
        Some((domain @ (bela_polys::domain::Dom::ZZ_I | bela_polys::domain::Dom::QQ_I), _)) => {
            Ok(Value::Domain(domain))
        }
        _ => Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute '_parent'",
            c.host.type_name(value)
        ))
        .into()),
    }
}
pub static DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "DomainElement",
    attrs: &[("_parent", parent)],
};
pub fn domain_rep(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, bela_polys::domain::Dom::ZZ_I)) =>
        {
            let bela_polys::domain::Dom::ZZ_I = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            Ok(Value::str("ZZ_I"))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, bela_polys::domain::Dom::QQ_I)) =>
        {
            let bela_polys::domain::Dom::QQ_I = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            Ok(Value::str("QQ_I"))
        }
        _ => Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'rep'",
            c.host.type_name(value)
        ))
        .into()),
    }
}
pub static DOMAIN_DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "Domain",
    attrs: &[("rep", domain_rep)],
};
crate::register_value_attrs! { DATA, DOMAIN_DATA, }
crate::register_ops! { GAUSSIANELEMENT_DUNDER_REPR, GAUSSIANELEMENT_DUNDER_STR, }
