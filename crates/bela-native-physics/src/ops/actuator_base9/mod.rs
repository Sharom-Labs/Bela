//! Mechanics' abstract actuator interface on the general object model.
use crate::bind::Args;
use crate::object::{
    attr,
    class::{ClassAttrs, ClassSpec},
};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};

pub static INIT: Op = Op::method(
    "ActuatorBase.__init__",
    "sympy.physics.mechanics.actuator.ActuatorBase.__init__",
    "ActuatorBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static TO_LOADS: Op = Op::method(
    "ActuatorBase.to_loads",
    "sympy.physics.mechanics.actuator.ActuatorBase.to_loads",
    "ActuatorBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "ActuatorBase.__repr__",
    "sympy.physics.mechanics.actuator.ActuatorBase.__repr__",
    "ActuatorBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
pub fn pass(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::None)
}
pub fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = attr::get(c, &a.value(0), "__class__")?;
    let name = attr::get(c, &cls, "__name__")?;
    Ok(Value::str(&format!("{}()", c.host.format_object(&name)?)))
}
crate::register_ops! { INIT, TO_LOADS, REPR, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.actuator.ActuatorBase",
    name: "ActuatorBase",
    module: "sympy.physics.mechanics.actuator",
    properties: &[],
    methods: &[&INIT, &TO_LOADS, &REPR],
};
pub static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__abstractmethods__", || {
        Value::FrozenSet(vec![Value::str("to_loads")])
    })],
};
crate::register_classes! { CLASS, }
crate::register_class_attrs! { ATTRS, }
