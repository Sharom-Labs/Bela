//! Modular scalar source protocols over ordinary numeric attributes.
//! Scaffolded with just new-op --class sympy.polys.domains.modularinteger.ModularInteger.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
const MODULE: &str = "sympy.polys.domains.modularinteger";
macro_rules! method {
    ($id:ident, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("ModularInteger.", $name),
            concat!("sympy.polys.domains.modularinteger.ModularInteger.", $name),
            "ModularInteger",
            &[pos("self", Ty::Any)],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(MODULARINTEGER_DUNDER_POS, "__pos__", |_, a| Ok(a.value(0)));
method!(MODULARINTEGER_DUNDER_HASH, "__hash__", hash);
method!(MODULARINTEGER_DUNDER_STR, "__str__", string);
method!(MODULARINTEGER_DUNDER_INT, "__int__", integer);
method!(MODULARINTEGER_DUNDER_BOOL, "__bool__", boolean);
fn hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, MODULE, "hash", Value::Builtin("hash"))?;
    let key = Value::Tuple(vec![
        attr::get(c, &a.value(0), "val")?,
        attr::get(c, &a.value(0), "mod")?,
    ]);
    if matches!(function, Value::Builtin("hash")) {
        Ok(Value::int(c.host.hash_value(&key)?))
    } else {
        base::construct(c, &function, vec![key], vec![])
    }
}
fn string(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // CPython lowers this literal %-format to sequential string conversions.
    let val = attr::get(c, &a.value(0), "val")?;
    let val = c.host.format_object(&val)?;
    let modulus = attr::get(c, &a.value(0), "mod")?;
    let modulus = c.host.format_object(&modulus)?;
    Ok(Value::str(&format!("{val} mod {modulus}")))
}
fn integer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, MODULE, "int", Value::Builtin("int"))?;
    let val = attr::get(c, &a.value(0), "val")?;
    if matches!(function, Value::Builtin("int")) {
        Ok(Value::Int(c.host.int(&val)?))
    } else {
        base::construct(c, &function, vec![val], vec![])
    }
}
fn boolean(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, MODULE, "bool", Value::Builtin("bool"))?;
    let val = attr::get(c, &a.value(0), "val")?;
    if matches!(function, Value::Builtin("bool")) {
        Ok(Value::Bool(c.truthy(&val)?))
    } else {
        base::construct(c, &function, vec![val], vec![])
    }
}

// Existing immutable residues already own this mathematical data. Actual
// runtime/general objects retain their own attributes and protocols.
fn data(c: &Ctx<'_>, value: &Value, modulus: bool) -> Result<Value> {
    use bela_polys::domain::{Coef, Dom};
    match crate::elements::element_of(c, value)? {
        Some((Dom::FF(field), Coef::Mod(val))) => {
            Ok(Value::Int(bela_core::Integer::from_big(if modulus {
                field.p.clone()
            } else {
                val
            })))
        }
        _ => Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            c.host.type_name(value),
            if modulus { "mod" } else { "val" }
        ))
        .into()),
    }
}
static DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "DomainElement",
    attrs: &[
        ("val", |c, v| data(c, v, false)),
        ("mod", |c, v| data(c, v, true)),
    ],
};
crate::register_value_attrs! { DATA, }
crate::register_ops! {
    MODULARINTEGER_DUNDER_HASH, MODULARINTEGER_DUNDER_STR,
    MODULARINTEGER_DUNDER_INT, MODULARINTEGER_DUNDER_POS, MODULARINTEGER_DUNDER_BOOL,
}
