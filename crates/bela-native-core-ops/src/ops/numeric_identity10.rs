//! ComplexInfinity's previously uncovered identity rounding operations.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { FLOOR, CEILING, }
pub static FLOOR: Op = Op::method(
    "ComplexInfinity.floor",
    "sympy.core.numbers.ComplexInfinity.floor",
    "ComplexInfinity",
    &[pos("self", Ty::Any)],
    Ty::Any,
    identity,
)
.borrow_objects();
pub static CEILING: Op = Op::method(
    "ComplexInfinity.ceiling",
    "sympy.core.numbers.ComplexInfinity.ceiling",
    "ComplexInfinity",
    &[pos("self", Ty::Any)],
    Ty::Any,
    identity,
)
.borrow_objects();
pub fn identity(_: &Ctx<'_>, args: &Args) -> Result<Value> {
    Ok(args.value(0))
}
