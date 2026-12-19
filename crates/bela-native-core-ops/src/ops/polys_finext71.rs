//! Finite-extension expression and unit protocols over live source fields.
//! Scaffolded with just new-op --class for both extension classes.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static AS_EXPR: Op = Op::method(
    "ExtensionElement.as_expr",
    "sympy.polys.agca.extensions.ExtensionElement.as_expr",
    "ExtensionElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |c, a| {
        let element = a.value(0);
        let extension = attr::get(c, &element, "ext")?;
        attr::call(c, &extension, "to_sympy", vec![element])
    },
)
.borrow_objects();
pub static IS_UNIT: Op = Op::method(
    "MonogenicFiniteExtension.is_unit",
    "sympy.polys.agca.extensions.MonogenicFiniteExtension.is_unit",
    "MonogenicFiniteExtension",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    is_unit,
)
.borrow_objects();
pub fn is_unit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let element = a.value(1);
    if c.truthy(&attr::get(c, &this, "is_Field")?)? {
        let function = crate::object::base::global_value(
            c,
            "sympy.polys.agca.extensions",
            "bool",
            Value::Builtin("bool"),
        )?;
        return if matches!(function, Value::Builtin("bool")) {
            Ok(Value::Bool(c.truthy(&element)?))
        } else {
            crate::object::base::construct(c, &function, vec![element], vec![])
        };
    }
    if c.truthy(&attr::get(c, &element, "is_ground")?)? {
        let domain = attr::get(c, &this, "domain")?;
        // Lookup the method before evaluating its argument.
        let method = attr::get(c, &domain, "is_unit")?;
        let ground = attr::call(c, &element, "to_ground", vec![])?;
        return crate::object::base::construct(c, &method, vec![ground], vec![]);
    }
    Ok(Value::None)
}
pub static ELEMENT_FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "ExtensionElement",
    attrs: &[("is_ground", |c, element| {
        attr::get(c, &attr::get(c, element, "rep")?, "is_ground")
    })],
};
pub static DENSE_FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "DMP",
    attrs: &[("is_ground", |_, value| {
        let __n16_source_64 = value;
        let Some(polynomial) =
            bela_native_polys::models::transport::dense_polynomial(&__n16_source_64)
        else {
            unreachable!("dense polynomial metadata")
        };
        Ok(Value::Bool(bela_polys::densebasic::dmp_ground_p(
            &polynomial.rep,
            None,
            polynomial.lev,
        )))
    })],
};
pub static DOMAIN_FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "MonogenicFiniteExtension",
    attrs: &[("is_Field", |_, value| {
        let __n16_source_80 = value;
        let Some(bela_polys::domain::Dom::FinExt(extension)) =
            bela_native_polys::models::transport::domain(&__n16_source_80)
        else {
            unreachable!("finite domain metadata")
        };
        Ok(Value::Bool(extension.dom.is_field()))
    })],
};
crate::register_value_attrs! { ELEMENT_FIELDS, DENSE_FIELDS, DOMAIN_FIELDS, }
crate::register_ops! { AS_EXPR, IS_UNIT, }
