//! DomainScalar's owned (element, domain) records and domain arithmetic.
use super::domains::{dom, perr};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Ty, pos},
    runtime_object::RuntimeObject,
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
pub const CLASS: &str = "sympy.polys.matrices.domainscalar.DomainScalar";
pub fn record(element: Value, domain: Value) -> Value {
    Value::RuntimeObject(Arc::new(RuntimeObject {
        class: CLASS.into(),
        fields: vec![("element".into(), element), ("domain".into(), domain)],
        text: None,
        original: None,
    }))
}
fn wrap(coef: Coef, domain: Dom) -> Value {
    record(Value::element(&domain, coef), Value::Domain(domain))
}
fn scalar(ctx: &Ctx<'_>, v: &Value) -> Result<(Coef, Dom)> {
    let object = ctx
        .host
        .object_snapshot(v, CLASS)?
        .ok_or_else(|| Error::Type("expected DomainScalar".into()))?;
    let domain = dom(ctx, &object.attribute("domain")?)?;
    let coef = crate::elements::from_value(ctx, &object.attribute("element")?, &domain)?
        .ok_or_else(|| Error::Type("invalid domain element".into()))?;
    Ok((coef, domain))
}
fn to_domain(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (c, d) = scalar(ctx, &a.value(0))?;
    let k = dom(ctx, &a.value(1))?;
    let c = crate::elements::convert_from(ctx, &Value::element(&d, c), &k, &d)?;
    Ok(record(Value::element(&k, c), a.value(1)))
}
fn to_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (c, d) = scalar(ctx, &a.value(0))?;
    Ok(Value::Expr(ctx.core.domain_to_sympy(&c, &d)))
}
fn is_zero(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (c, _) = scalar(ctx, &a.value(0))?;
    Ok(Value::Bool(c.is_zero()))
}
fn is_one(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (c, d) = scalar(ctx, &a.value(0))?;
    Ok(Value::Bool(d.is_one(&c)))
}
fn from_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(1))?;
    let (d, mut cs) = ctx.core.domain_construct(&[e], false, None)?;
    Ok(wrap(cs.remove(0), d))
}
fn new(_ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(record(a.value(1), a.value(2)))
}
fn unify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (c, d) = scalar(ctx, &a.value(0))?;
    let (e, k) = scalar(ctx, &a.value(1))?;
    let u = d.unify(&k, None).map_err(perr)?;
    let c = u.convert_from(&c, &d).map_err(perr)?;
    let e = u.convert_from(&e, &k).map_err(perr)?;
    let owner = ctx.host.own_domain(u.clone())?;
    Ok(Value::Tuple(vec![
        record(Value::element(&u, c), owner.clone()),
        record(Value::element(&u, e), owner),
    ]))
}
macro_rules! query {
    ($id:ident,$name:literal,$kernel:ident) => {
        pub static $id: Op = Op::method(
            concat!("DomainScalar.", $name),
            concat!("sympy.polys.matrices.domainscalar.DomainScalar.", $name),
            "DomainScalar",
            &[pos("self", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
macro_rules! conversion {
    ($id:ident,$name:literal) => {
        pub static $id: Op = Op::method(
            concat!("DomainScalar.", $name),
            concat!("sympy.polys.matrices.domainscalar.DomainScalar.", $name),
            "DomainScalar",
            &[pos("self", Ty::Any), pos("domain", Ty::Any)],
            Ty::Any,
            to_domain,
        )
        .borrow_objects();
    };
}
query!(TO_SYMPY, "to_sympy", to_sympy);
query!(IS_ZERO, "is_zero", is_zero);
query!(IS_ONE, "is_one", is_one);
conversion!(TO_DOMAIN, "to_domain");
conversion!(CONVERT_TO, "convert_to");
pub static FROM_SYMPY: Op = Op::method(
    "DomainScalar.from_sympy",
    "sympy.polys.matrices.domainscalar.DomainScalar.from_sympy",
    "DomainScalar",
    &[pos("cls", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    from_sympy,
)
.classmethod();
pub static NEW: Op = Op::method(
    "DomainScalar.new",
    "sympy.polys.matrices.domainscalar.DomainScalar.new",
    "DomainScalar",
    &[
        pos("cls", Ty::Any),
        pos("element", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    new,
)
.classmethod()
.borrow_objects();
pub static UNIFY: Op = Op::method(
    "DomainScalar.unify",
    "sympy.polys.matrices.domainscalar.DomainScalar.unify",
    "DomainScalar",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    unify,
)
.borrow_objects();
