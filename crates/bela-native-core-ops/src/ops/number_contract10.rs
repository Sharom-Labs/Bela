//! Previously uncovered Number base contracts (concrete numeric overrides stay).
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

crate::register_ops! { NUMBER_FLOOR, NUMBER_CEILING, }

pub static NUMBER_FLOOR: Op = Op::method(
    "Number.floor",
    "sympy.core.numbers.Number.floor",
    "Number",
    &[pos("self", Ty::Any)],
    Ty::Any,
    floor,
)
.borrow_objects();
pub static NUMBER_CEILING: Op = Op::method(
    "Number.ceiling",
    "sympy.core.numbers.Number.ceiling",
    "Number",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ceiling,
)
.borrow_objects();

pub fn floor(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    missing(c, args, "floor")
}
pub fn ceiling(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    missing(c, args, "ceiling")
}
pub fn missing(c: &Ctx<'_>, args: &Args, method: &str) -> Result<Value> {
    let class = attr::get(c, &args.value(0), "__class__")?;
    let name = attr::get(c, &class, "__name__")?;
    let name = c.host.to_str(&name)?;
    Err(Error::NotImplemented(format!("{name} needs .{method}() method")).into())
}
