//! System lookups return the first live object whose name compares equal.
use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
/// Shared source loop; equality results are truth-tested, not identity-shortcut.
fn lookup(c: &Ctx<'_>, a: &Args, field: &str) -> Result<Value> {
    let values = attr::get(c, &a.value(0), field)?;
    let iterator = iter::of(c, &values)?;
    while let Some(value) = c.host.next_item(&iterator)? {
        let name = attr::get(c, &value, "name")?;
        let equal = c.host.rich_compare("==", &name, &a.value(1))?;
        if c.truthy(&equal)? {
            return Ok(value);
        }
    }
    Ok(Value::None)
}
pub static BODY: Op = Op::method(
    "System.get_body",
    "sympy.physics.mechanics.system.System.get_body",
    "System",
    &[pos("self", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |c, a| lookup(c, a, "_bodies"),
)
.borrow_objects();
pub static JOINT: Op = Op::method(
    "System.get_joint",
    "sympy.physics.mechanics.system.System.get_joint",
    "System",
    &[pos("self", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |c, a| lookup(c, a, "_joints"),
)
.borrow_objects();
crate::register_ops! {BODY,JOINT}
