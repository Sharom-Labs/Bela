//! ReferenceFrame's source display method needs only general attribute access.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

fn str_(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "name")
}

pub static FRAME_STR: Op = Op::method(
    "ReferenceFrame.__str__",
    "sympy.physics.vector.frame.ReferenceFrame.__str__",
    "ReferenceFrame",
    &[pos("self", Ty::Any)],
    Ty::Any,
    str_,
)
.borrow_objects();

crate::register_ops! { FRAME_STR }
