//! Gaussian scalar source protocols over ordinary numeric attributes.
//! Scaffolded with just new-op --class GaussianElement.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub const MODULE: &str = "sympy.polys.domains.gaussiandomains";
macro_rules! method {
    ($id:ident, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("GaussianElement.", $name),
            concat!(
                "sympy.polys.domains.gaussiandomains.GaussianElement.",
                $name
            ),
            "GaussianElement",
            &[pos("self", Ty::Any)],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(GAUSSIANELEMENT_DUNDER_POS, "__pos__", |_, a| Ok(a.value(0)));
method!(GAUSSIANELEMENT_DUNDER_BOOL, "__bool__", truth);
method!(GAUSSIANELEMENT_DUNDER_HASH, "__hash__", hash);
pub fn boolean(c: &Ctx<'_>, this: &Value, name: &str) -> Result<Value> {
    let function = base::global_value(c, MODULE, "bool", Value::Builtin("bool"))?;
    let value = attr::get(c, this, name)?;
    if matches!(function, Value::Builtin("bool")) {
        Ok(Value::Bool(c.truthy(&value)?))
    } else {
        base::construct(c, &function, vec![value], vec![])
    }
}
pub fn truth(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let first = boolean(c, &a.value(0), "x")?;
    if c.truthy(&first)? {
        Ok(first)
    } else {
        boolean(c, &a.value(0), "y")
    }
}
pub fn hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, MODULE, "hash", Value::Builtin("hash"))?;
    let pair = Value::Tuple(vec![
        attr::get(c, &a.value(0), "x")?,
        attr::get(c, &a.value(0), "y")?,
    ]);
    if matches!(function, Value::Builtin("hash")) {
        Ok(Value::int(c.host.hash_value(&pair)?))
    } else {
        base::construct(c, &function, vec![pair], vec![])
    }
}

// The numeric leaves already own these immutable mathematical coordinates.
// Read them through ordinary value metadata, not a receiver-specific profile.
pub fn coordinate(c: &Ctx<'_>, value: &Value, imaginary: bool) -> Result<Value> {
    use bela_polys::domain::{Coef, Dom};
    let coordinate = match crate::elements::element_of(c, value)? {
        Some((Dom::ZZ_I, Coef::GInt(pair))) => {
            Value::Int(bela_core::Integer::from_big(if imaginary {
                pair.1.clone()
            } else {
                pair.0.clone()
            }))
        }
        Some((Dom::QQ_I, Coef::GRat(pair))) => Value::element(
            &Dom::QQ,
            Coef::Rat(if imaginary {
                pair.1.clone()
            } else {
                pair.0.clone()
            }),
        ),
        _ => {
            return Err(bela_core::Error::Attribute(format!(
                "'{}' object has no attribute '{}'",
                c.host.type_name(value),
                if imaginary { "y" } else { "x" }
            ))
            .into());
        }
    };
    Ok(coordinate)
}
pub static ATTRS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "DomainElement",
    attrs: &[
        ("x", |c, v| coordinate(c, v, false)),
        ("y", |c, v| coordinate(c, v, true)),
    ],
};
crate::register_value_attrs! { ATTRS, }
crate::register_ops! { GAUSSIANELEMENT_DUNDER_POS, GAUSSIANELEMENT_DUNDER_BOOL, GAUSSIANELEMENT_DUNDER_HASH, }
