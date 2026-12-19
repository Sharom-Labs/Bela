//! Reverse a wire index with Source's two ordered, raw subtractions.
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
fn flip(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let difference = raw_ops::binary(c, Arith::Sub, &a.value(1), &a.value(0))?;
    raw_ops::binary(c, Arith::Sub, &difference, &Value::int(1))
}
pub static FLIP_INDEX: Op = Op::function(
    "flip_index",
    "sympy.physics.quantum.qasm.flip_index",
    &[pos("i", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    flip,
)
.borrow_objects();
crate::register_ops! { FLIP_INDEX }
