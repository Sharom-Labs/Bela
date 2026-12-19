//! Shared-table operations of `sympy.codegen.cfunctions` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use num_traits::ToPrimitive;
use bela_core::{Error, Integer, Node, Special};

/// `eval(cls, arg)`
pub static EXP2_EVAL: Op = Op::method(
    "exp2.eval",
    "sympy.codegen.cfunctions.exp2.eval",
    "exp2",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    exp2_eval,
)
.classmethod()
.borrow_objects();

fn exp2_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let arg = a.value(1);
    if !flag(c, &arg, "is_number")? {
        return Ok(Value::None);
    }
    let two = Value::Expr(c.core.integer(2));
    if let Some(value) = crate::raw_ops::operand(c, &arg, "__rpow__")? {
        return Ok(Value::Expr(
            c.core.pow(&c.core.integer(2), &c.sympify_expr(&value)?)?,
        ));
    }
    c.host
        .binary_object("**", &two, &arg)?
        .ok_or_else(|| Error::Type("unsupported operand for power".into()).into())
}

/// `eval(cls, k)`
pub static SCHURNUMBER_EVAL: Op = Op::method(
    "SchurNumber.eval",
    "sympy.combinatorics.schur_number.SchurNumber.eval",
    "SchurNumber",
    &[pos("cls", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    schurnumber_eval,
)
.classmethod()
.borrow_objects();

fn schurnumber_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = a.value(1);
    if !flag(c, &k, "is_Number")? {
        return Ok(Value::None);
    }
    if c.host
        .basic_expr(&k)?
        .is_some_and(|e| matches!(e.node(), Node::Special(Special::Infinity)))
    {
        return Ok(k);
    }
    if flag(c, &k, "is_zero")? {
        return Ok(Value::Expr(c.core.zero()));
    }
    if !flag(c, &k, "is_integer")? || flag(c, &k, "is_negative")? {
        return Err(Error::InvalidArgument("k should be a positive integer".into()).into());
    }
    let n = c.host.int(&k)?.to_big();
    Ok(n.to_u64()
        .and_then(bela_combinatorics::schur::known_schur_number)
        .map_or(Value::None, |n| {
            Value::Expr(c.core.integer(Integer::from_big(n.into())))
        }))
}

crate::register_ops! {
    EXP2_EVAL,
    SCHURNUMBER_EVAL,
}

fn flag(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    let attribute = if matches!(value, Value::Expr(_)) && c.host.native_attributes(value, &[name]) {
        super::assumptions_more7::fact(c, value, name.strip_prefix("is_").unwrap_or(name))?
    } else {
        c.host.borrow_attr(value, name)?
    };
    c.truthy(&attribute)
}
