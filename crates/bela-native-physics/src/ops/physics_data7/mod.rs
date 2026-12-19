//! Owned physics container access for adapters and standalone C clients.
use crate::{Args, Ctx, Op, Result, Ty, Value, op::pos, physics_data};
use bela_core::Error;
fn state(c: &Ctx<'_>, value: &Value) -> Result<physics_data::State> {
    c.host
        .shared_object(value)?
        .and_then(|o| o.typed::<physics_data::Container>())
        .ok_or_else(|| Error::Type("expected shared physics container".into()).into())
}
fn read(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    physics_data::read(&state(c, &a.value(0))?)
}
fn replace(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = physics_data::own(a.value(1))?;
    physics_data::write(&state(c, &a.value(0))?, physics_data::projection(&value)?)?;
    Ok(Value::None)
}
pub static READ: Op = Op::function(
    "_physics_data_read",
    "sympy_bela._runtime._physics_data_read",
    &[pos("object", Ty::Any)],
    Ty::Any,
    read,
);
pub static REPLACE: Op = Op::function(
    "_physics_data_replace",
    "sympy_bela._runtime._physics_data_replace",
    &[pos("object", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    replace,
);
