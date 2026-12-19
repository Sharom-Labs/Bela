//! Source BodyBase display methods over general attribute dispatch.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

fn str_(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "name")
}
fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let obj = a.value(0);
    let cls = attr::get(c, &obj, "__class__")?;
    let cls_name = attr::get(c, &cls, "__name__")?;
    let cls_name = c.host.format_object(&cls_name)?;
    let name = c.host.repr(&attr::get(c, &obj, "name")?)?;
    let masscenter = c.host.repr(&attr::get(c, &obj, "masscenter")?)?;
    let mass = c.host.repr(&attr::get(c, &obj, "mass")?)?;
    Ok(Value::str(&format!(
        "{cls_name}({name}, masscenter={masscenter}, mass={mass})"
    )))
}
pub static BODYBASE_STR: Op = Op::method(
    "BodyBase.__str__",
    "sympy.physics.mechanics.body_base.BodyBase.__str__",
    "BodyBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    str_,
)
.borrow_objects();
pub static BODYBASE_REPR: Op = Op::method(
    "BodyBase.__repr__",
    "sympy.physics.mechanics.body_base.BodyBase.__repr__",
    "BodyBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
crate::register_ops! { BODYBASE_STR, BODYBASE_REPR }
