//! Quaternion addition through live scalar and constructor protocols.

use super::quaternion_wrappers11::{global, math_argument};
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::assume::{Fact, ask};
use bela_core::{Error, Func};

pub static QUATERNION_ADD: Op = Op::method(
    "Quaternion.add",
    "sympy.algebras.quaternion.Quaternion.add",
    "Quaternion",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    add,
)
.borrow_objects();

pub fn sum(c: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    raw_ops::binary(
        c,
        Arith::Add,
        &math_argument(c, left)?,
        &math_argument(c, right)?,
    )
}

pub fn part(c: &Ctx<'_>, other: &Value, name: &str, function: Func) -> Result<Value> {
    base::call_global(
        c,
        "sympy.algebras.quaternion",
        name,
        vec![other.clone()],
        vec![],
        |c, args| {
            Ok(Value::Expr(
                c.core.func(function, &[c.sympify_expr(&args[0])?])?,
            ))
        },
    )
}

pub fn flag(c: &Ctx<'_>, value: &Value, name: &str, fact: Fact) -> Result<bool> {
    if !c.host.exports_containers()
        && let Value::Expr(expr) = value
    {
        return Ok(ask(expr, fact) == Some(true));
    }
    c.truthy(&attr::get(c, value, name)?)
}

pub fn add(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let q = args.value(0);
    let other = base::call_global(
        c,
        "sympy.algebras.quaternion",
        "sympify",
        vec![args.value(1)],
        vec![],
        |c, values| c.host.call_operation(c, &super::SYMPIFY, values),
    )?;
    let class = global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )?;
    let constructor;
    let components = if !c.host.instance_of(&other, &class)? {
        if c.truthy(&attr::get(c, &q, "real_field")?)?
            && flag(c, &other, "is_complex", Fact::Complex)?
        {
            constructor = global(
                c,
                "Quaternion",
                Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
            )?;
            vec![
                sum(c, part(c, &other, "re", Func::Re)?, attr::get(c, &q, "a")?)?,
                sum(c, part(c, &other, "im", Func::Im)?, attr::get(c, &q, "b")?)?,
                attr::get(c, &q, "c")?,
                attr::get(c, &q, "d")?,
            ]
        } else if flag(c, &other, "is_commutative", Fact::Commutative)? {
            constructor = global(
                c,
                "Quaternion",
                Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
            )?;
            vec![
                sum(c, attr::get(c, &q, "a")?, other)?,
                attr::get(c, &q, "b")?,
                attr::get(c, &q, "c")?,
                attr::get(c, &q, "d")?,
            ]
        } else {
            return Err(Error::InvalidArgument(
                "Only commutative expressions can be added with a Quaternion.".into(),
            )
            .into());
        }
    } else {
        constructor = global(
            c,
            "Quaternion",
            Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
        )?;
        ["a", "b", "c", "d"]
            .into_iter()
            .map(|name| sum(c, attr::get(c, &q, name)?, attr::get(c, &other, name)?))
            .collect::<Result<Vec<_>>>()?
    };
    base::construct(c, &constructor, components, vec![])
}

crate::register_ops! { QUATERNION_ADD, }
