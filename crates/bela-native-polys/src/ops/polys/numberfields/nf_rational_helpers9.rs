//! Shared-table operations of `sympy.polys.numberfields.utilities` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `is_rat(c)`
pub static IS_RAT: Op = Op::function(
    "is_rat",
    "sympy.polys.numberfields.utilities.is_rat",
    &[pos("c", Ty::Any)],
    Ty::Any,
    is_rat,
)
.borrow_objects();

fn is_rat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    if c.host.exports_containers() {
        if c.host
            .instance_of(&value, &Value::Class("builtins.int".into()))?
        {
            return Ok(Value::Bool(true));
        }
        for name in ["ZZ", "QQ"] {
            let fallback = Value::Domain(if name == "ZZ" {
                bela_polys::domain::Dom::ZZ
            } else {
                bela_polys::domain::Dom::QQ
            });
            let domain = crate::object::base::global_value(
                c,
                "sympy.polys.numberfields.utilities",
                name,
                fallback,
            )?;
            let result = crate::object::attr::call(c, &domain, "of_type", vec![value.clone()])?;
            if name == "QQ" || c.host.truthy(&result)? {
                return Ok(result);
            }
        }
        return Ok(Value::Bool(false));
    }
    Ok(Value::Bool(
        matches!(value, Value::Int(_) | Value::Bool(_))
            || crate::elements::of_type(c, &bela_polys::domain::Dom::ZZ, &value)?
            || crate::elements::of_type(c, &bela_polys::domain::Dom::QQ, &value)?,
    ))
}

/// `get_num_denom(c)`
pub static GET_NUM_DENOM: Op = Op::function(
    "get_num_denom",
    "sympy.polys.numberfields.utilities.get_num_denom",
    &[pos("c", Ty::Any)],
    Ty::Any,
    get_num_denom,
)
.borrow_objects();

fn get_num_denom(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domain = crate::object::base::global_value(
        c,
        "sympy.polys.numberfields.utilities",
        "QQ",
        Value::Domain(bela_polys::domain::Dom::QQ),
    )?;
    if c.host.exports_containers() {
        let value = crate::object::base::construct(c, &domain, vec![a.value(0)], vec![])?;
        return Ok(Value::Tuple(vec![
            crate::object::attr::get(c, &value, "numerator")?,
            crate::object::attr::get(c, &value, "denominator")?,
        ]));
    }
    let canonical = if let Some(d) = crate::models::transport::domain(&(&domain)) {
        Some(d.clone())
    } else {
        c.host.domain_object(&domain)?
    };
    if matches!(canonical, Some(bela_polys::domain::Dom::QQ)) {
        let q = crate::elements::convert(c, &a.value(0), &bela_polys::domain::Dom::QQ)?;
        let bela_polys::domain::Coef::Rat(q) = q else {
            unreachable!("QQ conversion")
        };
        return Ok(Value::Tuple(vec![
            Value::Int(bela_core::Integer::from(q.numer().clone())),
            Value::Int(bela_core::Integer::from(q.denom().clone())),
        ]));
    }
    let r = crate::object::base::construct(c, &domain, vec![a.value(0)], vec![])?;
    Ok(Value::Tuple(vec![
        crate::object::attr::get(c, &r, "numerator")?,
        crate::object::attr::get(c, &r, "denominator")?,
    ]))
}

crate::register_ops! {
    IS_RAT,
    GET_NUM_DENOM,
}
