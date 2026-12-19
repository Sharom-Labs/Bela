//! Coplanarity of rotation arcs through repeated live axis operations.
#[allow(unused_imports)]
use bela_algebras::prelude::*;

use super::quaternion_wrappers11::global;
use crate::object::{attr, base, class, instance, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_algebras::quaternion::Operand;
use bela_algebras::quaternion::Quaternion;

pub static QUATERNION_ARC_COPLANAR: Op = Op::method(
    "Quaternion.arc_coplanar",
    "sympy.algebras.quaternion.Quaternion.arc_coplanar",
    "Quaternion",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    arc_coplanar,
)
.borrow_objects();

pub fn quaternion(c: &Ctx<'_>, value: &Value) -> Result<Quaternion> {
    let norm = attr::get(c, value, "_norm")?;
    Ok(Quaternion {
        a: c.sympify_expr(&attr::get(c, value, "a")?)?,
        b: c.sympify_expr(&attr::get(c, value, "b")?)?,
        c: c.sympify_expr(&attr::get(c, value, "c")?)?,
        d: c.sympify_expr(&attr::get(c, value, "d")?)?,
        real_field: c.truthy(&attr::get(c, value, "real_field")?)?,
        norm: if norm.is_none() {
            None
        } else {
            Some(c.sympify_expr(&norm)?)
        },
    })
}

pub fn binary(c: &Ctx<'_>, op: &str, left: Value, right: Value) -> Result<Value> {
    if c.host.exports_containers() {
        if let Some(result) = c.host.binary_object(op, &left, &right)? {
            return Ok(result);
        }
    } else {
        let (forward, reflected) = if op == "-" {
            ("__sub__", "__rsub__")
        } else {
            ("__add__", "__radd__")
        };
        for (value, name) in [(&left, forward), (&right, reflected)] {
            if let Some(state) = instance::of(value)
                && class::find_method(instance::spec(&state)?, name).is_some()
            {
                if let Some(result) = slot::binary(c, op, &left, &right)? {
                    return Ok(result);
                }
                break;
            }
        }
    }
    let left = quaternion(c, &left)?;
    let right = Operand::Quat(quaternion(c, &right)?);
    let result = if op == "-" {
        c.core.quaternion_sub(&left, &right)?
    } else {
        c.core.quaternion_add(&left, &right)?
    };
    let cls = global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )?;
    base::construct(
        c,
        &cls,
        [result.a, result.b, result.c, result.d]
            .map(Value::Expr)
            .to_vec(),
        vec![],
    )
}

pub fn arc_coplanar(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = a.value(0);
    let right = a.value(1);
    if c.truthy(&attr::call(c, &left, "is_zero_quaternion", vec![])?)?
        || c.truthy(&attr::call(c, &right, "is_zero_quaternion", vec![])?)?
    {
        return Err(bela_core::Error::InvalidArgument(
            "Neither of the given quaternions can be 0".into(),
        )
        .into());
    }
    let fuzzy_or = global(c, "fuzzy_or", Value::Builtin("fuzzy_or"))?;
    let first = attr::call(c, &left, "axis", vec![])?;
    let second = attr::call(c, &right, "axis", vec![])?;
    let difference = binary(c, "-", first, second)?;
    let same = attr::call(c, &difference, "is_zero_quaternion", vec![])?;
    let first = attr::call(c, &left, "axis", vec![])?;
    let second = attr::call(c, &right, "axis", vec![])?;
    let sum = binary(c, "+", first, second)?;
    let opposite = attr::call(c, &sum, "is_zero_quaternion", vec![])?;
    base::construct(
        c,
        &fuzzy_or,
        vec![Value::List(vec![same, opposite])],
        vec![],
    )
}

crate::register_ops! { QUATERNION_ARC_COPLANAR, }
