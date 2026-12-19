//! Componentwise Quaternion integration with live fields and module bindings.
use super::quaternion_wrappers11::{call, global};
use crate::object::attr;
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

pub static QUATERNION_INTEGRATE: Op = Op::method(
    "Quaternion.integrate",
    "sympy.algebras.quaternion.Quaternion.integrate",
    "Quaternion",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    integration,
)
.borrow_objects();
crate::register_ops! { QUATERNION_INTEGRATE, }

pub fn integration(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // The outer constructor is loaded before evaluating the four integrals.
    let cls = global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )?;
    let q = a.value(0);
    let mut components = Vec::new();
    for field in ["a", "b", "c", "d"] {
        let integrate = global(c, "integrate", Value::Builtin("integrate"))?;
        let mut args = vec![attr::get(c, &q, field)?];
        args.extend(a.varargs.clone());
        components.push(call(c, &integrate, args)?);
    }
    call(c, &cls, components)
}
