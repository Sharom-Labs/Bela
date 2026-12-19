//! Scalar vector compositions: no nominal vector construction or type checks.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.vector.vector";
/// The existing scalar operation is the default; hosted replacements stay live.
fn scalar(c: &Ctx<'_>, function: Value, value: Value) -> Result<Value> {
    if matches!(function, Value::Builtin("_vector_scalar53")) {
        return Ok(Value::Expr(
            c.core
                .func(bela_core::Func::Acos, &[c.sympify_expr(&value)?])?,
        ));
    }
    base::construct(c, &function, vec![value], vec![])
}
fn angle(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let first = attr::call(c, &a.value(0), "normalize", vec![])?;
    let second = attr::call(c, &a.value(1), "normalize", vec![])?;
    let acos = base::global_value(c, HOME, "acos", Value::Builtin("_vector_scalar53"))?;
    let dot = attr::call(c, &first, "dot", vec![second])?;
    scalar(c, acos, dot)
}
pub static ANGLE: Op = Op::method(
    "Vector.angle_between",
    "sympy.physics.vector.vector.Vector.angle_between",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("vec", Ty::Any)],
    Ty::Any,
    angle,
)
.borrow_objects();
crate::register_ops! {ANGLE}
