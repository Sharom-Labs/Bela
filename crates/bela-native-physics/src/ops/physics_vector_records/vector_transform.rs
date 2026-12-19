//! Vector component mapping and per-frame decomposition.
use super::kinematics::item;
use crate::object::{attr, base, dict, iter, list};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Ctx, Result, Value};
use bela_core::Error;

fn make(c: &Ctx<'_>, args: Value) -> Result<Value> {
    let class = match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => class,
        None => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    };
    base::construct(c, &class, vec![args], vec![])
}
pub fn map(
    c: &Ctx<'_>,
    this: &Value,
    method: &str,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Value> {
    let out = dict::new(dict::Flavor::Dict);
    if method == "applyfunc" {
        let function = args
            .first()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        if !c.host.is_callable(function) {
            return Err(Error::Type("`f` must be callable.".into()).into());
        }
    }
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(pair) = c.host.next_object(&cursor)? {
        let matrix = item(c, &pair, 0)?;
        let value = if method == "simplify" {
            let simplify = base::global_value(c, "sympy", "simplify", Value::Builtin("simplify"))?;
            base::construct(c, &simplify, vec![matrix], vec![])?
        } else {
            attr::call_kw(c, &matrix, method, args.to_vec(), kwargs.to_vec())?
        };
        dict::set_item(c, &out, item(c, &pair, 1)?, value)?;
    }
    make(c, Value::Shared(out.object()))
}
pub fn separate(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let out = dict::new(dict::Flavor::Dict);
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(pair) = c.host.next_object(&cursor)? {
        let frame = item(c, &pair, 1)?;
        let value = make(c, Value::Shared(list::new(vec![pair]).object()))?;
        dict::set_item(c, &out, frame, value)?;
    }
    Ok(Value::Shared(out.object()))
}
pub static APPLY: Op = Op::method(
    "PhysicsVector.applyfunc",
    "sympy.physics.vector.vector.Vector.applyfunc",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    |c, a| map(c, &a.value(0), "applyfunc", &[a.value(1)], &[]),
)
.source_frame();
pub static DOIT: Op = Op::method(
    "PhysicsVector.doit",
    "sympy.physics.vector.vector.Vector.doit",
    "PhysicsVector",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    |c, a| map(c, &a.value(0), "doit", &[], &a.varkw),
)
.source_frame();
pub static SIMPLIFY: Op = Op::method(
    "PhysicsVector.simplify",
    "sympy.physics.vector.vector.Vector.simplify",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| map(c, &a.value(0), "simplify", &[], &[]),
)
.source_frame();
pub static SUBS: Op = Op::method(
    "PhysicsVector.subs",
    "sympy.physics.vector.vector.Vector.subs",
    "PhysicsVector",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| map(c, &a.value(0), "subs", &a.varargs, &a.varkw),
)
.source_frame();
pub static XREPLACE: Op = Op::method(
    "PhysicsVector.xreplace",
    "sympy.physics.vector.vector.Vector.xreplace",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("rule", Ty::Any)],
    Ty::Any,
    |c, a| map(c, &a.value(0), "xreplace", &[a.value(1)], &[]),
)
.source_frame();
pub static SEPARATE: Op = Op::method(
    "PhysicsVector.separate",
    "sympy.physics.vector.vector.Vector.separate",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| separate(c, &a.value(0)),
)
.source_frame();
crate::register_ops! { APPLY, DOIT, SIMPLIFY, SUBS, XREPLACE, SEPARATE, }
