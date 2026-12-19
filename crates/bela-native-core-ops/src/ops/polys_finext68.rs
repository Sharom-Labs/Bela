//! Finite-extension source protocols over ordinary attributes.
//! Scaffolded with just new-op --class MonogenicFiniteExtension.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static MONOGENICFINITEEXTENSION_CHARACTERISTIC: Op = Op::method(
    "MonogenicFiniteExtension.characteristic",
    "sympy.polys.agca.extensions.MonogenicFiniteExtension.characteristic",
    "MonogenicFiniteExtension",
    &[pos("self", Ty::Any)],
    Ty::Any,
    characteristic,
)
.borrow_objects();
pub static MONOGENICFINITEEXTENSION_IS_NEGATIVE: Op = Op::method(
    "MonogenicFiniteExtension.is_negative",
    "sympy.polys.agca.extensions.MonogenicFiniteExtension.is_negative",
    "MonogenicFiniteExtension",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    |_, _| Ok(Value::Bool(false)),
)
.borrow_objects();

pub fn characteristic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domain = attr::get(c, &a.value(0), "domain")?;
    attr::call(c, &domain, "characteristic", vec![])
}

// Existing mathematical leaves own the ground domain. Runtime/general
// objects continue to supply their own ordinary attributes instead.
pub fn ground(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    match value {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| {
                    matches!(__n16_data, bela_polys::domain::Dom::FinExt(_))
                }) =>
        {
            let bela_polys::domain::Dom::FinExt(extension) =
                bela_native_polys::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            Ok(Value::Domain(extension.dom.clone()))
        }
        _ => Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'domain'",
            c.host.type_name(value)
        ))
        .into()),
    }
}
pub static FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "MonogenicFiniteExtension",
    attrs: &[("domain", ground)],
};
crate::register_value_attrs! { FIELDS, }
crate::register_ops! { MONOGENICFINITEEXTENSION_CHARACTERISTIC, MONOGENICFINITEEXTENSION_IS_NEGATIVE, }
