//! Deprecated hybrid Body policy, retaining installed bugs.
use crate::object::class::ClassSpec;
use crate::object::{attr, base, list, slot};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
fn cls(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let spec = match name {
        "Body" => &CLASS,
        "Particle" => &crate::ops::slim_ph5_body::PARTICLE,
        "RigidBody" => &crate::ops::slim_ph5_rigid::CLASS,
        "ReferenceFrame" => &crate::ops::physics_vector_records::frame::CLASS,
        "Point" => &crate::ops::point_position108::CLASS,
        "Dyadic" => &crate::ops::physics_vector_records::dyadic_state::CLASS,
        "Inertia" => &crate::ops::slim_ph5_inertia::CLASS,
        _ => unreachable!(),
    };
    base::global_value(
        c,
        "sympy.physics.mechanics",
        name,
        Value::ClassIdentity(spec.identity()),
    )
}
fn vector_class(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let spec = match name {
        "Point" => &crate::ops::point_position108::CLASS,
        "ReferenceFrame" => &crate::ops::physics_vector_records::frame::CLASS,
        "Vector" => &crate::ops::physics_vector_owner108::CLASS,
        _ => unreachable!(),
    };
    base::global_value(
        c,
        "sympy.physics.vector",
        name,
        Value::ClassIdentity(spec.identity()),
    )
}
fn symbol(c: &Ctx<'_>, name: &Value, suffix: &str) -> Result<Value> {
    // Source captures Symbol before the actual name addition callback.
    let factory = base::global_value(c, "sympy", "Symbol", Value::Builtin("_ph5_legacy_symbol"))?;
    let label = raw_ops::binary(c, Arith::Add, name, &Value::str(suffix))?;
    if matches!(factory, Value::Builtin("_ph5_legacy_symbol")) {
        Ok(Value::Expr(c.core.symbol(&c.host.to_str(&label)?)))
    } else {
        base::construct(c, &factory, vec![label], vec![])
    }
}
fn warn(c: &Ctx<'_>) -> Result<()> {
    let warning = base::global_value(
        c,
        "sympy.utilities.exceptions",
        "sympy_deprecation_warning",
        Value::Builtin("_ph5_no_runtime_warning"),
    )?;
    if !matches!(warning, Value::Builtin("_ph5_no_runtime_warning")) {
        base::construct(
            c,
            &warning,
            vec![Value::str(
                "\n            Support for the Body class has been removed, as its functionality is\n            fully captured by RigidBody and Particle.\n            ",
            )],
            vec![
                ("deprecated_since_version".into(), Value::str("1.13")),
                (
                    "active_deprecations_target".into(),
                    Value::str("deprecated-mechanics-body-class"),
                ),
            ],
        )?;
    }
    Ok(())
}
fn initialize(
    c: &Ctx<'_>,
    this: &Value,
    name: &Value,
    center: &Value,
    mass: &Value,
    frame: &Value,
    inertia: &Value,
) -> Result<Value> {
    warn(c)?;
    attr::set(c, this, "_loads", Value::Shared(list::new(vec![]).object()))?;
    let frame = if crate::ops::slim_ph5_body::none(c, frame) {
        let factory = cls(c, "ReferenceFrame")?;
        let label = raw_ops::binary(c, Arith::Add, name, &Value::str("_frame"))?;
        base::construct(c, &factory, vec![label], vec![])?
    } else {
        frame.clone()
    };
    let center = if crate::ops::slim_ph5_body::none(c, center) {
        let factory = cls(c, "Point")?;
        let label = raw_ops::binary(c, Arith::Add, name, &Value::str("_masscenter"))?;
        base::construct(c, &factory, vec![label], vec![])?
    } else {
        center.clone()
    };
    let i = if crate::ops::slim_ph5_body::none(c, inertia)
        && crate::ops::slim_ph5_body::none(c, mass)
    {
        let xx = symbol(c, name, "_ixx")?;
        let yy = symbol(c, name, "_iyy")?;
        let zz = symbol(c, name, "_izz")?;
        let zx = symbol(c, name, "_izx")?;
        let xy = symbol(c, name, "_ixy")?;
        let yz = symbol(c, name, "_iyz")?;
        attr::call(
            c,
            &cls(c, "Inertia")?,
            "from_inertia_scalars",
            vec![center.clone(), frame.clone(), xx, yy, zz, xy, yz, zx],
        )?
    } else {
        Value::Tuple(vec![inertia.clone(), center.clone()])
    };
    let m = if crate::ops::slim_ph5_body::none(c, mass) {
        symbol(c, name, "_mass")?
    } else {
        mass.clone()
    };
    attr::call(c, &center, "set_vel", vec![frame.clone(), Value::int(0)])?;
    let base = base::global_value(
        c,
        "sympy.physics.mechanics.body_base",
        "BodyBase",
        Value::ClassIdentity(crate::ops::slim_ph5_body::BASE.identity()),
    )?;
    base::construct(
        c,
        &attr::get(c, &base, "__init__")?,
        vec![this.clone(), name.clone(), center, m],
        vec![],
    )?;
    attr::set(c, this, "frame", frame)?;
    if crate::ops::slim_ph5_body::none(c, inertia) && !crate::ops::slim_ph5_body::none(c, mass) {
        attr::set(
            c,
            this,
            "_central_inertia",
            base::construct(c, &cls(c, "Dyadic")?, vec![Value::int(0)], vec![])?,
        )?;
    } else {
        attr::set(c, this, "inertia", i)?;
    }
    Ok(Value::None)
}
fn rigid(c: &Ctx<'_>, this: &Value) -> Result<bool> {
    attr::has(c, this, "_inertia")
}
fn display(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let class = cls(
        c,
        if c.truthy(&attr::get(c, this, "is_rigidbody")?)? {
            "RigidBody"
        } else {
            "Particle"
        },
    )?;
    base::construct(
        c,
        &attr::get(c, &class, "__repr__")?,
        vec![this.clone()],
        vec![],
    )
}
fn inertia(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if c.truthy(&attr::get(c, this, "is_rigidbody")?)? {
        let descriptor = attr::get(c, &cls(c, "RigidBody")?, "inertia")?;
        base::construct(
            c,
            &attr::get(c, &descriptor, "fget")?,
            vec![this.clone()],
            vec![],
        )
    } else {
        Ok(Value::Tuple(vec![
            attr::get(c, this, "central_inertia")?,
            attr::get(c, this, "masscenter")?,
        ]))
    }
}
fn kinetic(c: &Ctx<'_>, this: &Value, frame: &Value) -> Result<Value> {
    let frame = if c.host.instance_of(frame, &cls(c, "Body")?)? {
        // Deliberately the class descriptor, not body.frame: installed bug.
        attr::get(c, &cls(c, "Body")?, "frame")?
    } else {
        frame.clone()
    };
    let name = attr::get(c, this, "name")?;
    let center = attr::get(c, this, "masscenter")?;
    let body = if c.truthy(&attr::get(c, this, "is_rigidbody")?)? {
        let factory = cls(c, "RigidBody")?;
        let f = attr::get(c, this, "frame")?;
        let m = attr::get(c, this, "mass")?;
        let i = attr::get(c, this, "central_inertia")?;
        base::construct(
            c,
            &factory,
            vec![name, center.clone(), f, m, Value::Tuple(vec![i, center])],
            vec![],
        )?
    } else {
        let factory = cls(c, "Particle")?;
        let m = attr::get(c, this, "mass")?;
        base::construct(c, &factory, vec![name, center, m], vec![])?
    };
    attr::call(c, &body, "kinetic_energy", vec![frame])
}
fn load(
    c: &Ctx<'_>,
    this: &Value,
    force: &Value,
    point: &Value,
    reaction: &Value,
    reaction_point: &Value,
    torque: bool,
) -> Result<Value> {
    let location = if torque {
        Value::None
    } else if c.host.instance_of(point, &vector_class(c, "Point")?)? {
        point.clone()
    } else if crate::ops::slim_ph5_body::none(c, point) {
        attr::get(c, this, "masscenter")?
    } else {
        return Err(Error::Type("Force must be applied to a point on the body.".into()).into());
    };
    if !c.host.instance_of(force, &vector_class(c, "Vector")?)? {
        return Err(Error::Type(
            if torque {
                "A Vector must be supplied to add torque."
            } else {
                "Force must be a vector."
            }
            .into(),
        )
        .into());
    }
    if !crate::ops::slim_ph5_body::none(c, reaction) {
        let negative = raw_ops::negate(c, force)?;
        if torque {
            attr::call(c, reaction, "apply_torque", vec![negative])?;
        } else {
            c.host.call_method_preserving(
                reaction,
                "apply_force",
                vec![negative],
                vec![("point".into(), reaction_point.clone())],
            )?;
        }
    }
    let mut force = force.clone();
    let loads = attr::get(c, this, "_loads")?;
    let iterator = c.host.iterator(&loads)?;
    while let Some(load) = c.host.next_object(&iterator)? {
        let loc = if torque {
            attr::get(c, this, "frame")?
        } else {
            location.clone()
        };
        if slot::contains(c, &load, &loc)? {
            force = raw_ops::binary(
                c,
                Arith::Add,
                &force,
                &slot::get_item(c, &load, &Value::int(1))?,
            )?;
            attr::call(c, &loads, "remove", vec![load])?;
            break;
        }
    }
    let location = if torque {
        attr::get(c, this, "frame")?
    } else {
        location
    };
    attr::call(
        c,
        &attr::get(c, this, "_loads")?,
        "append",
        vec![Value::Tuple(vec![location, force])],
    )?;
    Ok(Value::None)
}
fn remove(c: &Ctx<'_>, this: &Value, about: &Value) -> Result<Value> {
    let about = if !crate::ops::slim_ph5_body::none(c, about) {
        if !c.host.instance_of(about, &vector_class(c, "Point")?)? {
            return Err(
                Error::Type("Load is applied about Point or ReferenceFrame.".into()).into(),
            );
        }
        about.clone()
    } else {
        attr::get(c, this, "frame")?
    };
    let loads = attr::get(c, this, "_loads")?;
    let iterator = c.host.iterator(&loads)?;
    while let Some(load) = c.host.next_object(&iterator)? {
        if slot::contains(c, &load, &about)? {
            attr::call(c, &loads, "remove", vec![load])?;
            break;
        }
    }
    Ok(Value::None)
}
fn motion(c: &Ctx<'_>, this: &Value, body: &Value, kind: &str) -> Result<Value> {
    let frame = if c
        .host
        .instance_of(body, &vector_class(c, "ReferenceFrame")?)?
    {
        body.clone()
    } else if c.host.instance_of(body, &cls(c, "Body")?)? {
        attr::get(c, body, "frame")?
    } else {
        return Err(Error::UnboundLocal(
            "cannot access local variable 'frame' where it is not associated with a value".into(),
        )
        .into());
    };
    if kind == "vel" {
        attr::call(c, &attr::get(c, this, "masscenter")?, "vel", vec![frame])
    } else {
        attr::call(c, &attr::get(c, this, "frame")?, kind, vec![frame])
    }
}
fn parallel(c: &Ctx<'_>, this: &Value, point: &Value, frame: &Value) -> Result<Value> {
    let name = if c.truthy(&attr::get(c, this, "is_rigidbody")?)? {
        "RigidBody"
    } else {
        "Particle"
    };
    let function = attr::get(c, &cls(c, name)?, "parallel_axis")?;
    base::construct(
        c,
        &function,
        vec![this.clone(), point.clone(), frame.clone()],
        vec![],
    )
}
// CLASS and operation metadata appended in the next preparation step.

// Append to legacy_body_policy.rs when activating.
use crate::object::class::{ClassAttrs, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, opt, pos};
fn init_args(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    initialize(
        c,
        &a.value(0),
        &a.value(1),
        &a.value(2),
        &a.value(3),
        &a.value(4),
        &a.value(5),
    )
}
pub static INIT: Op = Op::method(
    "Body.__init__",
    "sympy.physics.mechanics.body.Body.__init__",
    "Body",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        opt("masscenter", Ty::Any, Lit::None),
        opt("mass", Ty::Any, Lit::None),
        opt("frame", Ty::Any, Lit::None),
        opt("central_inertia", Ty::Any, Lit::None),
    ],
    Ty::Any,
    init_args,
)
.borrow_objects()
.source_frame();
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph5_legacy_init",
    "sympy_bela._runtime._slim_ph5_legacy_init",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("masscenter", Ty::Any),
        pos("mass", Ty::Any),
        pos("frame", Ty::Any),
        pos("central_inertia", Ty::Any),
    ],
    Ty::Any,
    init_args,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "Body.__repr__",
    "sympy.physics.mechanics.body.Body.__repr__",
    "Body",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| display(c, &a.value(0)),
)
.borrow_objects();
pub static KINETIC: Op = Op::method(
    "Body.kinetic_energy",
    "sympy.physics.mechanics.body.Body.kinetic_energy",
    "Body",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| kinetic(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static FORCE: Op = Op::method(
    "Body.apply_force",
    "sympy.physics.mechanics.body.Body.apply_force",
    "Body",
    &[
        pos("self", Ty::Any),
        pos("force", Ty::Any),
        opt("point", Ty::Any, Lit::None),
        opt("reaction_body", Ty::Any, Lit::None),
        opt("reaction_point", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        load(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
            false,
        )
    },
)
.borrow_objects();
pub static TORQUE: Op = Op::method(
    "Body.apply_torque",
    "sympy.physics.mechanics.body.Body.apply_torque",
    "Body",
    &[
        pos("self", Ty::Any),
        pos("torque", Ty::Any),
        opt("reaction_body", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        load(
            c,
            &a.value(0),
            &a.value(1),
            &Value::None,
            &a.value(2),
            &Value::None,
            true,
        )
    },
)
.borrow_objects();
pub static REMOVE: Op = Op::method(
    "Body.remove_load",
    "sympy.physics.mechanics.body.Body.remove_load",
    "Body",
    &[pos("self", Ty::Any), opt("about", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| remove(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
macro_rules! motion_op {
    ($id:ident,$name:literal,$kind:literal) => {
        pub static $id: Op = Op::method(
            concat!("Body.", $name),
            concat!("sympy.physics.mechanics.body.Body.", $name),
            "Body",
            &[pos("self", Ty::Any), pos("body", Ty::Any)],
            Ty::Any,
            |c, a| motion(c, &a.value(0), &a.value(1), $kind),
        )
        .borrow_objects();
    };
}
motion_op!(VELOCITY, "masscenter_vel", "vel");
motion_op!(ANGULAR, "ang_vel_in", "ang_vel_in");
motion_op!(DCM, "dcm", "dcm");
pub static PARALLEL: Op = Op::method(
    "Body.parallel_axis",
    "sympy.physics.mechanics.body.Body.parallel_axis",
    "Body",
    &[
        pos("self", Ty::Any),
        pos("point", Ty::Any),
        opt("frame", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| parallel(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
fn set_inertia(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    // The source setter reads body.py's binding; the getter reads the facade.
    let class = base::global_value(
        c,
        "sympy.physics.mechanics.body",
        "RigidBody",
        Value::ClassIdentity(crate::ops::slim_ph5_rigid::CLASS.identity()),
    )?;
    let descriptor = attr::get(c, &class, "inertia")?;
    let setter = attr::get(c, &descriptor, "fset")?;
    base::construct(c, &setter, vec![this.clone(), value], vec![])?;
    Ok(())
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.body.Body",
    name: "Body",
    module: "sympy.physics.mechanics.body",
    methods: &[
        &INIT, &REPR, &KINETIC, &FORCE, &TORQUE, &REMOVE, &VELOCITY, &ANGULAR, &DCM, &PARALLEL,
    ],
    properties: &[
        Property {
            name: "loads",
            get: |c, v| attr::get(c, v, "_loads"),
            set: None,
        },
        Property {
            name: "inertia",
            get: inertia,
            set: Some(set_inertia),
        },
        Property {
            name: "is_rigidbody",
            get: |c, v| rigid(c, v).map(Value::Bool),
            set: None,
        },
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[
        &crate::ops::slim_ph5_rigid::CLASS,
        &crate::ops::slim_ph5_body::PARTICLE,
        &crate::ops::slim_ph5_body::BASE,
    ],
    layout: Layout::Dict,
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_ops! {INIT,INIT_CODEC,GET_INERTIA,GET_RIGID,REPR,KINETIC,FORCE,TORQUE,REMOVE,VELOCITY,ANGULAR,DCM,PARALLEL,}
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
crate::register_class_attrs! {ATTRS,}

pub static GET_INERTIA: Op = Op::function(
    "_slim_ph5_legacy_inertia",
    "sympy_bela._runtime._slim_ph5_legacy_inertia",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| inertia(c, &a.value(0)),
)
.borrow_objects();
pub static GET_RIGID: Op = Op::function(
    "_slim_ph5_legacy_rigid",
    "sympy_bela._runtime._slim_ph5_legacy_rigid",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| rigid(c, &a.value(0)).map(Value::Bool),
)
.borrow_objects();
