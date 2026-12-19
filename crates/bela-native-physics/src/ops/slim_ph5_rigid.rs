//! Shared mechanics state and mathematical policy.
//! Live rigid-body fields and exact installed constructor/setter frontiers.
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::object::{attr, base, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::physics_vector_records::vector_functions::product;
use crate::ops::slim_ph5_body::{BASE, none, point_inertia};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

fn vector_class(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let spec = match name {
        "Point" => &crate::ops::point_position108::CLASS,
        "ReferenceFrame" => &crate::ops::physics_vector_records::frame::CLASS,
        "Dyadic" => &crate::ops::physics_vector_records::dyadic_state::CLASS,
        _ => unreachable!(),
    };
    base::global_value(
        c,
        "sympy.physics.vector",
        name,
        Value::ClassIdentity(spec.identity()),
    )
}
fn inertia_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        "sympy.physics.mechanics.inertia",
        "Inertia",
        Value::ClassIdentity(crate::ops::slim_ph5_inertia::CLASS.identity()),
    )
}
fn item(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    slot::get_item(c, value, &Value::int(index))
}
fn set_frame(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    if !c
        .host
        .instance_of(&value, &vector_class(c, "ReferenceFrame")?)?
    {
        return Err(Error::Type("RigidBody frame must be a ReferenceFrame object.".into()).into());
    }
    attr::set(c, this, "_frame", value)
}
fn set_inertia(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    if slot::len(c, &value)? != 2
        || !c
            .host
            .instance_of(&item(c, &value, 0)?, &vector_class(c, "Dyadic")?)?
        || !c
            .host
            .instance_of(&item(c, &value, 1)?, &vector_class(c, "Point")?)?
    {
        return Err(Error::Type(
            "RigidBody inertia must be a tuple of the form (Dyadic, Point).".into(),
        )
        .into());
    }
    let owner = inertia_class(c)?;
    let record = base::construct(
        c,
        &owner,
        vec![item(c, &value, 0)?, item(c, &value, 1)?],
        vec![],
    )?;
    attr::set(c, this, "_inertia", record)?;
    let mass = attr::get(c, this, "mass")?;
    let center = attr::get(c, this, "masscenter")?;
    let position = attr::call(c, &center, "pos_from", vec![item(c, &value, 1)?])?;
    let frame = attr::get(c, this, "frame")?;
    let shifted = point_inertia(c, &mass, &position, &frame)?;
    let central = raw_ops::binary(c, Arith::Sub, &item(c, &value, 0)?, &shifted)?;
    attr::set(c, this, "_central_inertia", central)
}
fn set_central(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    if !c.host.instance_of(&value, &vector_class(c, "Dyadic")?)? {
        return Err(Error::Type("RigidBody inertia must be a Dyadic object.".into()).into());
    }
    let owner = inertia_class(c)?;
    let record = base::construct(
        c,
        &owner,
        vec![value, attr::get(c, this, "masscenter")?],
        vec![],
    )?;
    attr::set(c, this, "inertia", record)
}
fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let class = base::global_value(
        c,
        "sympy.physics.mechanics.body_base",
        "BodyBase",
        Value::ClassIdentity(BASE.identity()),
    )?;
    let function = attr::get(c, &class, "__init__")?;
    base::construct(
        c,
        &function,
        vec![this.clone(), a.value(1), a.value(2), a.value(4)],
        vec![],
    )?;
    let frame = a.value(3);
    let frame = if none(c, &frame) {
        let factory = vector_class(c, "ReferenceFrame")?;
        let label = c.host.to_str(&a.value(1))?;
        base::construct(
            c,
            &factory,
            vec![Value::str(&format!("{label}_frame"))],
            vec![],
        )?
    } else {
        frame
    };
    attr::set(c, &this, "frame", frame)?;
    let inertia = a.value(5);
    let inertia = if none(c, &inertia) {
        let symbol = base::global_value(c, "sympy", "Symbol", Value::Builtin("_ph5_rigid_symbol"))?;
        let mut values = Vec::with_capacity(6);
        for suffix in ["ixx", "iyy", "izz", "izx", "ixy", "iyz"] {
            let label = c.host.to_str(&a.value(1))?;
            let label = format!("{label}_{suffix}");
            values.push(if matches!(symbol, Value::Builtin("_ph5_rigid_symbol")) {
                Value::Expr(c.core.symbol(&label))
            } else {
                base::construct(c, &symbol, vec![Value::str(&label)], vec![])?
            });
        }
        let owner = inertia_class(c)?;
        attr::call(
            c,
            &owner,
            "from_inertia_scalars",
            vec![
                attr::get(c, &this, "masscenter")?,
                attr::get(c, &this, "frame")?,
                values[0].clone(),
                values[1].clone(),
                values[2].clone(),
                values[4].clone(),
                values[5].clone(),
                values[3].clone(),
            ],
        )?
    } else {
        inertia
    };
    attr::set(c, &this, "inertia", inertia)?;
    Ok(Value::None)
}
fn kinetic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let s = base::global_value(c, "sympy", "S", Value::Builtin("S"))?;
    let half = attr::get(c, &s, "Half")?;
    let frame = attr::get(c, &this, "frame")?;
    let left = attr::call(c, &frame, "ang_vel_in", vec![a.value(1)])?;
    let inertia = attr::get(c, &this, "central_inertia")?;
    let frame = attr::get(c, &this, "frame")?;
    let right = attr::call(c, &frame, "ang_vel_in", vec![a.value(1)])?;
    let right = product(c, &inertia, &right, "dot")?;
    let rotation = raw_ops::binary(c, Arith::Mul, &half, &product(c, &left, &right, "dot")?)?;
    let mass = attr::get(c, &this, "mass")?;
    let factor = raw_ops::binary(c, Arith::Mul, &half, &mass)?;
    let center = attr::get(c, &this, "masscenter")?;
    let left = attr::call(c, &center, "vel", vec![a.value(1)])?;
    let center = attr::get(c, &this, "masscenter")?;
    let right = attr::call(c, &center, "vel", vec![a.value(1)])?;
    let translation = raw_ops::binary(c, Arith::Mul, &factor, &product(c, &left, &right, "dot")?)?;
    raw_ops::binary(c, Arith::Add, &rotation, &translation)
}
fn parallel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let frame = a.value(2);
    let frame = if none(c, &frame) {
        attr::get(c, &this, "frame")?
    } else {
        frame
    };
    let central = attr::get(c, &this, "central_inertia")?;
    let mass = attr::get(c, &this, "mass")?;
    let center = attr::get(c, &this, "masscenter")?;
    let position = attr::call(c, &center, "pos_from", vec![a.value(1)])?;
    raw_ops::binary(
        c,
        Arith::Add,
        &central,
        &point_inertia(c, &mass, &position, &frame)?,
    )
}
macro_rules! field {
    ($name:literal, $raw:literal, $setter:expr) => {
        Property {
            name: $name,
            get: |c, this| attr::get(c, this, $raw),
            set: $setter,
        }
    };
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.rigidbody.RigidBody",
    name: "RigidBody",
    module: "sympy.physics.mechanics.rigidbody",
    properties: &[
        field!("frame", "_frame", Some(set_frame)),
        field!("inertia", "_inertia", Some(set_inertia)),
        field!("central_inertia", "_central_inertia", Some(set_central)),
        Property {
            name: "x",
            get: |c, this| attr::get(c, &attr::get(c, this, "frame")?, "x"),
            set: None,
        },
        Property {
            name: "y",
            get: |c, this| attr::get(c, &attr::get(c, this, "frame")?, "y"),
            set: None,
        },
        Property {
            name: "z",
            get: |c, this| attr::get(c, &attr::get(c, this, "frame")?, "z"),
            set: None,
        },
    ],
    methods: &[&INIT, &KINETIC, &PARALLEL],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
pub static INIT: Op = Op::method(
    "RigidBody.__init__",
    "sympy.physics.mechanics.rigidbody.RigidBody.__init__",
    "RigidBody",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        opt("masscenter", Ty::Any, Lit::None),
        opt("frame", Ty::Any, Lit::None),
        opt("mass", Ty::Any, Lit::None),
        opt("inertia", Ty::Any, Lit::None),
    ],
    Ty::Any,
    initialize,
)
.borrow_objects();
pub static KINETIC: Op = Op::method(
    "RigidBody.kinetic_energy",
    "sympy.physics.mechanics.rigidbody.RigidBody.kinetic_energy",
    "RigidBody",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    kinetic,
)
.borrow_objects();
pub static PARALLEL: Op = Op::method(
    "RigidBody.parallel_axis",
    "sympy.physics.mechanics.rigidbody.RigidBody.parallel_axis",
    "RigidBody",
    &[
        pos("self", Ty::Any),
        pos("point", Ty::Any),
        opt("frame", Ty::Any, Lit::None),
    ],
    Ty::Any,
    parallel,
)
.borrow_objects();
pub static SET: Op = Op::function(
    "_slim_ph5_rigid_set",
    "sympy_bela._runtime._slim_ph5_rigid_set",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Any),
        pos("kind", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        match c.string(&a.value(2), "kind")?.as_str() {
            "frame" => set_frame(c, &a.value(0), a.value(1))?,
            "inertia" => set_inertia(c, &a.value(0), a.value(1))?,
            "central_inertia" => set_central(c, &a.value(0), a.value(1))?,
            _ => return Err(Error::InvalidArgument("unknown rigid body field".into()).into()),
        }
        Ok(Value::None)
    },
)
.borrow_objects();
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }
crate::register_ops! { INIT, KINETIC, PARALLEL, SET, }
