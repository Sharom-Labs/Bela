//! Vector Point's display body uses only general attribute lookup.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

fn str_(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "name")
}

pub static POINT_STR: Op = Op::method(
    "Point.__str__",
    "sympy.physics.vector.point.Point.__str__",
    "PhysicsPoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    str_,
)
.borrow_objects();

crate::register_ops! { POINT_STR }
