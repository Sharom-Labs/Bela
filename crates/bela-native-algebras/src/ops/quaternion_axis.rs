//! Quaternion axes through the caller's vector-part and normalization methods.

use super::quaternion_wrappers11::global;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static QUATERNION_AXIS: Op = Op::method(
    "Quaternion.axis",
    "sympy.algebras.quaternion.Quaternion.axis",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    axis,
)
.borrow_objects();

pub fn axis(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector = attr::call(c, &a.value(0), "vector_part", vec![])?;
    let axis = attr::call(c, &vector, "normalize", vec![])?;
    let constructor = global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )?;
    let mut args = vec![Value::int(0)];
    for field in ["b", "c", "d"] {
        args.push(attr::get(c, &axis, field)?);
    }
    base::construct(c, &constructor, args, vec![])
}

crate::register_ops! { QUATERNION_AXIS, }
