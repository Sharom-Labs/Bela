//! Axis-angle extraction through normalization and live scalar protocols.

use super::quaternion_wrappers11::{call, global, math_argument};
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};

pub static QUATERNION_TO_AXIS_ANGLE: Op = Op::method(
    "Quaternion.to_axis_angle",
    "sympy.algebras.quaternion.Quaternion.to_axis_angle",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    to_axis_angle,
)
.borrow_objects();

pub fn binary(c: &Ctx<'_>, op: Arith, left: Value, right: Value) -> Result<Value> {
    raw_ops::binary(c, op, &math_argument(c, left)?, &math_argument(c, right)?)
}
pub fn to_axis_angle(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut q = a.value(0);
    let scalar = attr::get(c, &q, "a")?;
    if c.truthy(&attr::get(c, &scalar, "is_negative")?)? {
        q = super::quaternion_mul::multiply(c, q, Value::int(-1))?;
    }
    let q = attr::call(c, &q, "normalize", vec![])?;
    let simplify = global(c, "trigsimp", Value::Builtin("trigsimp"))?;
    let acos = global(c, "acos", Value::Class("acos".into()))?;
    let scalar = attr::get(c, &q, "a")?;
    let cosine = call(c, &acos, vec![scalar])?;
    let angle = call(
        c,
        &simplify,
        vec![binary(c, Arith::Mul, Value::int(2), cosine)?],
    )?;
    let sqrt = global(c, "sqrt", Value::Builtin("sqrt"))?;
    let left = attr::get(c, &q, "a")?;
    let right = attr::get(c, &q, "a")?;
    let square = binary(c, Arith::Mul, left, right)?;
    let radicand = binary(c, Arith::Sub, Value::int(1), square)?;
    let sine = call(c, &sqrt, vec![radicand])?;
    let mut axis = Vec::new();
    for field in ["b", "c", "d"] {
        let simplify = global(c, "trigsimp", Value::Builtin("trigsimp"))?;
        let component = attr::get(c, &q, field)?;
        let quotient = c.host.div(
            c.core,
            &math_argument(c, component)?,
            &math_argument(c, sine.clone())?,
        )?;
        axis.push(call(c, &simplify, vec![quotient])?);
    }
    Ok(Value::Tuple(vec![Value::Tuple(axis), angle]))
}

crate::register_ops! { QUATERNION_TO_AXIS_ANGLE, }
