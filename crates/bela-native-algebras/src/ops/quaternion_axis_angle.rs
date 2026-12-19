//! Rotation quaternions from an axis and angle, preserving caller arithmetic.

use super::quaternion_wrappers11::{call, global, math_argument};
use crate::object::{base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

pub static QUATERNION_FROM_AXIS_ANGLE: Op = Op::method(
    "Quaternion.from_axis_angle",
    "sympy.algebras.quaternion.Quaternion.from_axis_angle",
    "Quaternion",
    &[
        pos("cls", Ty::Any),
        pos("vector", Ty::Any),
        pos("angle", Ty::Any),
    ],
    Ty::Any,
    from_axis_angle,
)
.classmethod()
.borrow_objects();

pub fn coordinates(c: &Ctx<'_>, vector: &Value) -> Result<Vec<Value>> {
    if let Some(items) = c.host.exact_unpack_items(vector)? {
        let count = items.len();
        if count != 3 {
            let message = if count < 3 {
                format!("not enough values to unpack (expected 3, got {count})")
            } else {
                format!("too many values to unpack (expected 3, got {count})")
            };
            return Err(Error::InvalidArgument(message).into());
        }
        return Ok(items);
    }
    if !c.host.supports_iteration(vector)? && !c.host.iterable(vector)? {
        return Err(Error::Type(format!(
            "cannot unpack non-iterable {} object",
            c.host.type_name(vector)
        ))
        .into());
    }
    let iterator = iter::of(c, vector)?;
    let mut items = Vec::new();
    for i in 0..3 {
        items.push(c.host.next_object(&iterator)?.ok_or_else(|| {
            Error::InvalidArgument(format!("not enough values to unpack (expected 3, got {i})"))
        })?);
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 3)".into()).into());
    }
    Ok(items)
}

pub fn binary(c: &Ctx<'_>, op: Arith, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, op, &math_argument(c, a)?, &math_argument(c, b)?)
}

pub fn from_axis_angle(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector = coordinates(c, &a.value(1))?;
    let sqrt = global(c, "sqrt", Value::Builtin("sqrt"))?;
    let x2 = raw_ops::square(c, &math_argument(c, vector[0].clone())?)?;
    let y2 = raw_ops::square(c, &math_argument(c, vector[1].clone())?)?;
    let xy = binary(c, Arith::Add, x2, y2)?;
    let z2 = raw_ops::square(c, &math_argument(c, vector[2].clone())?)?;
    let norm = call(c, &sqrt, vec![binary(c, Arith::Add, xy, z2)?])?;
    let mut normalized = Vec::new();
    for coordinate in vector {
        if !c.host.exports_containers() && matches!(coordinate, Value::Bool(_)) {
            return Err(Error::Type(format!(
                "unsupported operand type(s) for /: 'bool' and '{}'",
                c.host.type_name(&norm)
            ))
            .into());
        }
        normalized.push(c.host.div(c.core, &math_argument(c, coordinate)?, &norm)?);
    }
    let half = Value::Expr(c.core.rational(1, 2)?);
    let sin = global(c, "sin", Value::Class("sin".into()))?;
    let half_angle = binary(c, Arith::Mul, a.value(2), half.clone())?;
    let s = call(c, &sin, vec![half_angle])?;
    let cos = global(c, "cos", Value::Class("cos".into()))?;
    let half_angle = binary(c, Arith::Mul, a.value(2), half)?;
    let scalar = call(c, &cos, vec![half_angle])?;
    let mut args = vec![scalar];
    for coordinate in normalized {
        args.push(binary(c, Arith::Mul, coordinate, s.clone())?);
    }
    base::construct(c, &a.value(0), args, vec![])
}

crate::register_ops! { QUATERNION_FROM_AXIS_ANGLE, }
