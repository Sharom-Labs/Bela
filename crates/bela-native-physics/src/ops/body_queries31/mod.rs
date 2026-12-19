//! Body field/method compositions, without mathematical state profiles.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};

fn linear(c: &Ctx<'_>, a: &Args, field: &str) -> Result<Value> {
    let this = a.value(0);
    let mass = attr::get(c, &this, "mass")?;
    let point = attr::get(c, &this, field)?;
    let velocity = attr::call(c, &point, "vel", vec![a.value(1)])?;
    raw_ops::binary(c, Arith::Mul, &mass, &velocity)
}
fn angular(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let inertia = attr::get(c, &this, "central_inertia")?;
    let frame = attr::get(c, &this, "frame")?;
    let omega = attr::call(c, &frame, "ang_vel_in", vec![a.value(2)])?;
    let mass = attr::get(c, &this, "mass")?;
    let point = attr::get(c, &this, "masscenter")?;
    let position = attr::call(c, &point, "pos_from", vec![a.value(1)])?;
    let point = attr::get(c, &this, "masscenter")?;
    let velocity = attr::call(c, &point, "vel", vec![a.value(2)])?;
    let spin = attr::call(c, &inertia, "dot", vec![omega])?;
    // LOAD_METHOD happens before evaluation of the multiplication argument.
    let cross = attr::get(c, &position, "cross")?;
    let momentum = raw_ops::binary(c, Arith::Mul, &mass, &velocity)?;
    let orbital = base::construct(c, &cross, vec![momentum], vec![])?;
    raw_ops::binary(c, Arith::Add, &spin, &orbital)
}
fn repr_field(c: &Ctx<'_>, this: &Value, field: &str) -> Result<String> {
    let f = base::global_value(
        c,
        "sympy.physics.mechanics.rigidbody",
        "repr",
        Value::Builtin("_body_repr31"),
    )?;
    let value = attr::get(c, this, field)?;
    if matches!(f, Value::Builtin("_body_repr31")) {
        c.host.repr(&value)
    } else {
        c.host
            .format_object(&base::construct(c, &f, vec![value], vec![])?)
    }
}
fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = attr::get(c, &this, "__class__")?;
    let name = c.host.format_object(&attr::get(c, &cls, "__name__")?)?;
    let label = repr_field(c, &this, "name")?;
    let point = repr_field(c, &this, "masscenter")?;
    let frame = repr_field(c, &this, "frame")?;
    let mass = repr_field(c, &this, "mass")?;
    let inertia = repr_field(c, &this, "inertia")?;
    Ok(Value::str(&format!(
        "{name}({label}, masscenter={point}, frame={frame}, mass={mass}, inertia={inertia})"
    )))
}

pub static PARTICLE_LINEAR: Op = Op::method(
    "Particle.linear_momentum",
    "sympy.physics.mechanics.particle.Particle.linear_momentum",
    "Particle",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| linear(c, a, "point"),
)
.borrow_objects();
pub static RIGID_LINEAR: Op = Op::method(
    "RigidBody.linear_momentum",
    "sympy.physics.mechanics.rigidbody.RigidBody.linear_momentum",
    "RigidBody",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| linear(c, a, "masscenter"),
)
.borrow_objects();
pub static RIGID_ANGULAR: Op = Op::method(
    "RigidBody.angular_momentum",
    "sympy.physics.mechanics.rigidbody.RigidBody.angular_momentum",
    "RigidBody",
    &[
        pos("self", Ty::Any),
        pos("point", Ty::Any),
        pos("frame", Ty::Any),
    ],
    Ty::Any,
    angular,
)
.borrow_objects();
pub static RIGID_REPR: Op = Op::method(
    "RigidBody.__repr__",
    "sympy.physics.mechanics.rigidbody.RigidBody.__repr__",
    "RigidBody",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
crate::register_ops! { PARTICLE_LINEAR, RIGID_LINEAR, RIGID_ANGULAR, RIGID_REPR }
