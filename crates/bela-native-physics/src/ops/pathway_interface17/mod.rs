//! The abstract pathway load body is a pass statement, on any receiver.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Value};

pub static PATHWAYBASE_TO_LOADS: Op = Op::method(
    "PathwayBase.to_loads",
    "sympy.physics.mechanics.pathway.PathwayBase.to_loads",
    "PathwayBase",
    &[pos("self", Ty::Any), pos("force", Ty::Any)],
    Ty::Any,
    |_: &Ctx<'_>, _: &Args| Ok(Value::None),
)
.borrow_objects();
crate::register_ops! { PATHWAYBASE_TO_LOADS, }
