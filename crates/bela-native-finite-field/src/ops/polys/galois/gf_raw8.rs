//! Raw symmetric representatives for finite-field coefficients.
//!
//! Retain caller arithmetic, floor-division and iterator order without
//! narrowing coefficients to the unsigned internal finite-field format.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `gf_int(a, p)`
pub static GF_INT: Op = Op::function(
    "gf_int",
    "sympy.polys.galoistools.gf_int",
    &[pos("a", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    gf_int,
)
.borrow_objects();

fn gf_int(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    symmetric(c, &a.value(0), &a.value(1))
}

/// `gf_to_int_poly(f, p, symmetric=True)`
pub static GF_TO_INT_POLY: Op = Op::function(
    "gf_to_int_poly",
    "sympy.polys.galoistools.gf_to_int_poly",
    &[
        pos("f", Ty::Any),
        pos("p", Ty::Any),
        opt("symmetric", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    gf_to_int_poly,
)
.borrow_objects();

fn gf_to_int_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    if !c.truthy(&a.value(2))? {
        return Ok(f);
    }
    let p = a.value(1);
    let iterator = c.host.iterator(&f)?;
    let mut out = vec![];
    while let Some(item) = c.host.next_item(&iterator)? {
        out.push(symmetric(c, &item, &p)?);
    }
    Ok(Value::List(out))
}

crate::register_ops! {
    GF_INT,
    GF_TO_INT_POLY,
}

fn half_floor(c: &Ctx<'_>, p: &Value) -> Result<Value> {
    let Some(value) = crate::raw_ops::operand(c, p, "__floordiv__")? else {
        return c
            .host
            .binary_object("//", p, &Value::int(2))?
            .ok_or_else(|| {
                Error::Type(format!(
                    "unsupported operand type(s) for //: '{}' and 'int'",
                    c.host.type_name(p)
                ))
                .into()
            });
    };
    let integer = match &value {
        Value::Int(n) => Some(n.clone()),
        Value::Bool(n) => Some(bela_core::Integer::Small(i64::from(*n))),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match (&e.dom, &e.coef) {
                (bela_polys::domain::Dom::ZZ, bela_polys::domain::Coef::Int(n)) => {
                    Some(bela_core::Integer::from_big(n.clone()))
                }
                (bela_polys::domain::Dom::QQ, bela_polys::domain::Coef::Rat(n)) => {
                    let (q, _) = bela_core::number::python_int::divide(
                        bela_core::number::python_int::Division::Floor,
                        n.numer(),
                        &(n.denom() * 2),
                    )?;
                    return Ok(Value::Int(q.into()));
                }
                _ => None,
            }
        }
        _ => None,
    };
    if let Some(n) = integer {
        return Ok(Value::Int(
            n.div_mod_floor(&bela_core::Integer::Small(2)).0,
        ));
    }
    if let Value::Float(value) = value {
        use bela_core::number::python_float::{Operation, Output, binary};
        let Output::Scalar(value) = binary(Operation::FloorDiv, value, 2.0)? else {
            unreachable!()
        };
        return Ok(Value::Float(value));
    }
    if let Value::Expr(e) = value {
        let e = c.core.div(&e, &c.core.integer(2))?;
        return Ok(Value::Expr(c.core.func(bela_core::Func::Floor, &[e])?));
    }
    c.host
        .binary_object("//", p, &Value::int(2))?
        .ok_or_else(|| {
            Error::Type(format!(
                "unsupported operand type(s) for //: '{}' and 'int'",
                c.host.type_name(p)
            ))
            .into()
        })
}

fn symmetric(c: &Ctx<'_>, value: &Value, p: &Value) -> Result<Value> {
    let half = half_floor(c, p)?;
    if c.host.compare("<=", value, &half)? {
        Ok(value.clone())
    } else {
        crate::raw_ops::binary(c, crate::Arith::Sub, value, p)
    }
}
