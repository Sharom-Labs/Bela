//! BodyBase's abstract interface bodies are source pass statements.
//! No state access or argument coercion is performed, even on unbound calls.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub fn pass(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::None)
}

pub static BODYBASE_ANGULAR_MOMENTUM: Op = Op::method(
    "BodyBase.angular_momentum",
    "sympy.physics.mechanics.body_base.BodyBase.angular_momentum",
    "BodyBase",
    &[
        pos("self", Ty::Any),
        pos("point", Ty::Any),
        pos("frame", Ty::Any),
    ],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static BODYBASE_KINETIC_ENERGY: Op = Op::method(
    "BodyBase.kinetic_energy",
    "sympy.physics.mechanics.body_base.BodyBase.kinetic_energy",
    "BodyBase",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static BODYBASE_LINEAR_MOMENTUM: Op = Op::method(
    "BodyBase.linear_momentum",
    "sympy.physics.mechanics.body_base.BodyBase.linear_momentum",
    "BodyBase",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static BODYBASE_PARALLEL_AXIS: Op = Op::method(
    "BodyBase.parallel_axis",
    "sympy.physics.mechanics.body_base.BodyBase.parallel_axis",
    "BodyBase",
    &[
        pos("self", Ty::Any),
        pos("point", Ty::Any),
        pos("frame", Ty::Any),
    ],
    Ty::Any,
    pass,
)
.borrow_objects();
crate::register_ops! {
    BODYBASE_ANGULAR_MOMENTUM, BODYBASE_KINETIC_ENERGY,
    BODYBASE_LINEAR_MOMENTUM, BODYBASE_PARALLEL_AXIS,
}
