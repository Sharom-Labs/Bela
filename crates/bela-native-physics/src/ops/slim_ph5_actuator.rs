//! Actuator immutable fields and constitutive/load policy.
use crate::error::NativeError;
use crate::object::{attr, base, list};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
fn strict(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let function = base::global_value(c, "sympy", "sympify", Value::Builtin("_ph5_strict"))?;
    if !matches!(function, Value::Builtin("_ph5_strict")) {
        return base::construct(
            c,
            &function,
            vec![value.clone()],
            vec![("strict".into(), Value::Bool(true))],
        );
    }
    c.host
        .try_sympify(c.core, value, true)?
        .ok_or_else(|| NativeError::Sympify {
            value: value.clone(),
            message: format!("SympifyError: {}", c.host.repr(value).unwrap_or_default()),
        })
}
fn expected(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let (module, key) = match name {
        "pathway" => ("sympy.physics.mechanics.pathway", "PathwayBase"),
        "axis" => ("sympy.physics.vector", "Vector"),
        "pin_joint" => ("sympy.physics.mechanics.joint", "PinJoint"),
        _ => ("sympy.physics.vector", "ReferenceFrame"),
    };
    let fallback = match name {
        "pathway" => Value::ClassIdentity(crate::ops::slim_ph5_pathway::BASE.identity()),
        "axis" => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
        "pin_joint" => Value::Class("sympy.physics.mechanics.joint.PinJoint".into()),
        _ => Value::ClassIdentity(crate::ops::physics_vector_records::frame::CLASS.identity()),
    };
    base::global_value(c, module, key, fallback)
}
fn type_error(c: &Ctx<'_>, value: &Value, name: &str, class: &Value) -> Result<NativeError> {
    Ok(Error::Type(format!(
        "Value {} passed to `{name}` was of type {}, must be {}.",
        c.host.repr(value)?,
        c.host.type_repr(value),
        c.host.to_str(class)?
    ))
    .into())
}
fn set(c: &Ctx<'_>, this: &Value, value: Value, name: &str) -> Result<()> {
    let field = format!("_{name}");
    if attr::has(c, this, &field)? {
        return Err(Error::Attribute(format!(
            "Can't set attribute `{name}` to {} as it is immutable.",
            c.host.repr(&value)?
        ))
        .into());
    }
    let value = match name {
        "pathway" | "axis" => {
            let class = expected(c, name)?;
            if !c.host.instance_of(&value, &class)? {
                return Err(type_error(c, &value, name, &class)?);
            }
            value
        }
        "target_frame" | "reaction_frame" => {
            let rigid = base::global_value(
                c,
                "sympy.physics.mechanics.rigidbody",
                "RigidBody",
                Value::ClassIdentity(crate::ops::slim_ph5_rigid::CLASS.identity()),
            )?;
            if c.host.instance_of(&value, &rigid)? {
                attr::get(c, &value, "frame")?
            } else {
                let class = expected(c, name)?;
                if !c.host.instance_of(&value, &class)?
                    && !(name == "reaction_frame" && crate::ops::slim_ph5_body::none(c, &value))
                {
                    return Err(type_error(c, &value, name, &class)?);
                }
                value
            }
        }
        _ => strict(c, &value)?,
    };
    attr::set(c, this, &field, value)
}
fn computed(_: &Ctx<'_>, _: &Value, _: Value) -> Result<()> {
    Err(Error::Attribute("Can't set computed attribute `force`.".into()).into())
}
fn duffing_init(
    c: &Ctx<'_>,
    this: &Value,
    linear: &Value,
    nonlinear: &Value,
    pathway: &Value,
    equilibrium: &Value,
) -> Result<Value> {
    attr::set(c, this, "linear_stiffness", strict(c, linear)?)?;
    attr::set(c, this, "nonlinear_stiffness", strict(c, nonlinear)?)?;
    attr::set(c, this, "equilibrium_length", strict(c, equilibrium)?)?;
    if !c.host.instance_of(pathway, &expected(c, "pathway")?)? {
        return Err(Error::Type("pathway must be an instance of PathwayBase.".into()).into());
    }
    attr::set(c, this, "_pathway", pathway.clone())?;
    Ok(Value::None)
}
fn friction_init(c: &Ctx<'_>, this: &Value, args: &Args) -> Result<Value> {
    let values: [Value; 6] = std::array::from_fn(|index| args.value(index + 1));
    let [mu, normal, path, vs, sigma, mus] = &values;
    let mu = if crate::ops::slim_ph5_body::none(c, mu) {
        Value::int(1)
    } else {
        strict(c, mu)?
    };
    attr::set(c, this, "_mu_k", mu)?;
    let mus = if crate::ops::slim_ph5_body::none(c, mus) {
        attr::get(c, this, "_mu_k")?
    } else {
        strict(c, mus)?
    };
    attr::set(c, this, "_mu_s", mus)?;
    attr::set(c, this, "_f_n", strict(c, normal)?)?;
    let sigma = if crate::ops::slim_ph5_body::none(c, sigma) {
        Value::int(0)
    } else {
        strict(c, sigma)?
    };
    attr::set(c, this, "_sigma", sigma)?;
    let vs = if !crate::ops::slim_ph5_body::none(c, vs)
        || c.truthy(&c.host.rich_compare("==", vs, &Value::int(0))?)?
    {
        strict(c, vs)?
    } else {
        Value::Float(0.01)
    };
    attr::set(c, this, "_v_s", vs)?;
    attr::set(c, this, "pathway", path.clone())?;
    Ok(Value::None)
}
fn force(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    match kind {
        "spring" => {
            let negative = raw_ops::negate(c, &attr::get(c, this, "stiffness")?)?;
            let path = attr::get(c, this, "pathway")?;
            let length = attr::get(c, &path, "length")?;
            let eq = attr::get(c, this, "equilibrium_length")?;
            raw_ops::binary(
                c,
                Arith::Mul,
                &negative,
                &raw_ops::binary(c, Arith::Sub, &length, &eq)?,
            )
        }
        "damper" => {
            let negative = raw_ops::negate(c, &attr::get(c, this, "damping")?)?;
            let path = attr::get(c, this, "pathway")?;
            raw_ops::binary(
                c,
                Arith::Mul,
                &negative,
                &attr::get(c, &path, "extension_velocity")?,
            )
        }
        "duffing" => {
            let path = attr::get(c, this, "pathway")?;
            let length = attr::get(c, &path, "length")?;
            let eq = attr::get(c, this, "equilibrium_length")?;
            let displacement = raw_ops::binary(c, Arith::Sub, &length, &eq)?;
            let negative = raw_ops::negate(c, &attr::get(c, this, "linear_stiffness")?)?;
            let linear = raw_ops::binary(c, Arith::Mul, &negative, &displacement)?;
            let nonlinear = attr::get(c, this, "nonlinear_stiffness")?;
            let power = raw_ops::natural_power(c, &displacement, 3)?;
            raw_ops::binary(
                c,
                Arith::Sub,
                &linear,
                &raw_ops::binary(c, Arith::Mul, &nonlinear, &power)?,
            )
        }
        "friction" => {
            let path = attr::get(c, this, "pathway")?;
            let v = attr::get(c, &path, "extension_velocity")?;
            let mu = attr::get(c, this, "mu_k")?;
            let n = attr::get(c, this, "f_n")?;
            let fc = raw_ops::binary(c, Arith::Mul, &mu, &n)?;
            let mu = attr::get(c, this, "mu_s")?;
            let n = attr::get(c, this, "f_n")?;
            let maximum = raw_ops::binary(c, Arith::Mul, &mu, &n)?;
            let st = if !crate::ops::slim_ph5_body::none(c, &attr::get(c, this, "v_s")?) {
                let difference = raw_ops::binary(c, Arith::Sub, &maximum, &fc)?;
                let exp = base::global_value(c, "sympy", "exp", Value::Builtin("exp"))?;
                let divisor = attr::get(c, this, "v_s")?;
                let ratio = raw_ops::true_divide(c, &v, &divisor)?;
                let square = raw_ops::square(c, &ratio)?;
                let exponent = raw_ops::negate(c, &square)?;
                let exponential = base::construct(c, &exp, vec![exponent], vec![])?;
                raw_ops::binary(c, Arith::Mul, &difference, &exponential)?
            } else {
                Value::int(0)
            };
            let viscous = if !crate::ops::slim_ph5_body::none(c, &attr::get(c, this, "sigma")?) {
                let sigma = attr::get(c, this, "sigma")?;
                raw_ops::binary(c, Arith::Mul, &sigma, &v)?
            } else {
                Value::int(0)
            };
            let sum = raw_ops::binary(c, Arith::Add, &fc, &st)?;
            let sign = base::global_value(c, "sympy", "sign", Value::Builtin("sign"))?;
            let signed = base::construct(c, &sign, vec![v], vec![])?;
            let negative = raw_ops::negate(c, &signed)?;
            let friction = raw_ops::binary(c, Arith::Mul, &sum, &negative)?;
            raw_ops::binary(c, Arith::Sub, &friction, &viscous)
        }
        _ => unreachable!(),
    }
}
fn loads(c: &Ctx<'_>, this: &Value, torque: bool) -> Result<Value> {
    debug_assert!(torque);
    let factory = base::global_value(
        c,
        "sympy.physics.mechanics.loads",
        "Torque",
        Value::ClassIdentity(crate::ops::slim_ph5_loads::TORQUE.identity()),
    )?;
    let target = attr::get(c, this, "target_frame")?;
    let torque = attr::get(c, this, "torque")?;
    let axis = attr::get(c, this, "axis")?;
    let first = base::construct(
        c,
        &factory,
        vec![target, raw_ops::binary(c, Arith::Mul, &torque, &axis)?],
        vec![],
    )?;
    let out = Value::Shared(list::new(vec![first]).object());
    if !crate::ops::slim_ph5_body::none(c, &attr::get(c, this, "reaction_frame")?) {
        let target = attr::get(c, this, "reaction_frame")?;
        let torque = attr::get(c, this, "torque")?;
        let negative = raw_ops::negate(c, &torque)?;
        let axis = attr::get(c, this, "axis")?;
        let load = base::construct(
            c,
            &factory,
            vec![target, raw_ops::binary(c, Arith::Mul, &negative, &axis)?],
            vec![],
        )?;
        attr::call(c, &out, "append", vec![load])?;
    }
    Ok(out)
}
fn pin(c: &Ctx<'_>, class: &Value, torque: &Value, joint: &Value) -> Result<Value> {
    let want = expected(c, "pin_joint")?;
    if !c.host.instance_of(joint, &want)? {
        return Err(type_error(c, joint, "pin_joint", &want)?);
    }
    let axis = attr::get(c, joint, "joint_axis")?;
    let child = attr::get(c, joint, "child_interframe")?;
    let parent = attr::get(c, joint, "parent_interframe")?;
    base::construct(c, class, vec![torque.clone(), axis, child, parent], vec![])
}
fn text(c: &Ctx<'_>, this: &Value, name: &str) -> Result<String> {
    c.host.display_object(&attr::get(c, this, name)?)
}
fn texts(c: &Ctx<'_>, this: &Value, names: &[&str]) -> Result<Vec<String>> {
    // Rust format! evaluates every getter before invoking any Display slot.
    let values = names
        .iter()
        .map(|name| attr::get(c, this, name))
        .collect::<Result<Vec<_>>>()?;
    values
        .iter()
        .map(|value| c.host.display_object(value))
        .collect()
}
fn display(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    let class = attr::get(c, this, "__class__")?;
    let name = c.string(&attr::get(c, &class, "__name__")?, "__name__")?;
    let out = match kind {
        "base" => format!("{name}()"),
        "force" | "damper" => {
            let v = texts(
                c,
                this,
                &[if kind == "force" { "force" } else { "damping" }, "pathway"],
            )?;
            format!("{name}({}, {})", v[0], v[1])
        }
        "spring" => {
            let v = texts(c, this, &["stiffness", "pathway"])?;
            let mut out = format!("{name}({}, {}", v[0], v[1]);
            let eq = attr::get(c, this, "equilibrium_length")?;
            let s = base::global_value(c, "sympy", "S", Value::Builtin("S"))?;
            let zero = attr::get(c, &s, "Zero")?;
            if !c.truthy(&c.host.rich_compare("==", &eq, &zero)?)? {
                out.push_str(&format!(
                    ", equilibrium_length={}",
                    text(c, this, "equilibrium_length")?
                ));
            }
            out.push(')');
            out
        }
        "torque" => {
            let v = texts(c, this, &["torque", "axis", "target_frame"])?;
            let mut out = format!("{name}({}, axis={}, target_frame={}", v[0], v[1], v[2]);
            if !crate::ops::slim_ph5_body::none(c, &attr::get(c, this, "reaction_frame")?) {
                out.push_str(&format!(
                    ", reaction_frame={}",
                    text(c, this, "reaction_frame")?
                ));
            }
            out.push(')');
            out
        }
        "duffing" => {
            let v = texts(
                c,
                this,
                &[
                    "linear_stiffness",
                    "nonlinear_stiffness",
                    "pathway",
                    "equilibrium_length",
                ],
            )?;
            format!(
                "{name}({}, {}, {}, equilibrium_length={})",
                v[0], v[1], v[2], v[3]
            )
        }
        "friction" => {
            let v = texts(
                c,
                this,
                &["_mu_k", "_mu_s", "_f_n", "pathway", "_v_s", "_sigma"],
            )?;
            format!(
                "{name}({}, {} {}, {}, {}, {})",
                v[0], v[1], v[2], v[3], v[4], v[5]
            )
        }
        _ => unreachable!(),
    };
    Ok(Value::str(&out))
}

// Append to actuator_policy.rs; expression-default S.Zero is required.
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos};
use crate::ops::actuator_base9::CLASS as BASE;
fn default_zero(c: &Ctx<'_>, v: Value) -> Value {
    if matches!(v, Value::Builtin("S.Zero")) {
        Value::Expr(c.core.integer(0))
    } else {
        v
    }
}
fn initialize(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let this = a.value(0);
    let fields: &[&str] = match a.op.receiver.expect("actuator receiver") {
        "ForceActuator" => &["force", "pathway"],
        "LinearSpring" => &["stiffness", "pathway", "equilibrium_length"],
        "LinearDamper" => &["damping", "pathway"],
        "TorqueActuator" => &["torque", "axis", "target_frame", "reaction_frame"],
        "DuffingSpring" => {
            return duffing_init(
                c,
                &this,
                &a.value(1),
                &a.value(2),
                &a.value(3),
                &default_zero(c, a.value(4)),
            );
        }
        "CoulombKineticFriction" => {
            return friction_init(c, &this, a);
        }
        _ => unreachable!(),
    };
    for (index, field) in fields.iter().enumerate() {
        let v = default_zero(c, a.value(index + 1));
        attr::set(c, &this, field, v)?;
    }
    Ok(Value::None)
}
macro_rules! init_op {
    ($id:ident,$class:literal,$parameters:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".__init__"),
            concat!("sympy.physics.mechanics.actuator.", $class, ".__init__"),
            $class,
            $parameters,
            Ty::Any,
            initialize,
        )
        .borrow_objects();
    };
}
init_op!(
    FORCE_INIT,
    "ForceActuator",
    &[
        pos("self", Ty::Any),
        pos("force", Ty::Any),
        pos("pathway", Ty::Any)
    ]
);
init_op!(
    SPRING_INIT,
    "LinearSpring",
    &[
        pos("self", Ty::Any),
        pos("stiffness", Ty::Any),
        pos("pathway", Ty::Any),
        opt("equilibrium_length", Ty::Any, Lit::Name("S.Zero"))
    ]
);
init_op!(
    DAMPER_INIT,
    "LinearDamper",
    &[
        pos("self", Ty::Any),
        pos("damping", Ty::Any),
        pos("pathway", Ty::Any)
    ]
);
init_op!(
    TORQUE_INIT,
    "TorqueActuator",
    &[
        pos("self", Ty::Any),
        pos("torque", Ty::Any),
        pos("axis", Ty::Any),
        pos("target_frame", Ty::Any),
        opt("reaction_frame", Ty::Any, Lit::None)
    ]
);
init_op!(
    DUFFING_INIT,
    "DuffingSpring",
    &[
        pos("self", Ty::Any),
        pos("linear_stiffness", Ty::Any),
        pos("nonlinear_stiffness", Ty::Any),
        pos("pathway", Ty::Any),
        opt("equilibrium_length", Ty::Any, Lit::Name("S.Zero"))
    ]
);
init_op!(
    FRICTION_INIT,
    "CoulombKineticFriction",
    &[
        pos("self", Ty::Any),
        pos("mu_k", Ty::Any),
        pos("f_n", Ty::Any),
        pos("pathway", Ty::Any),
        kwonly("v_s", Ty::Any, Lit::None),
        kwonly("sigma", Ty::Any, Lit::None),
        kwonly("mu_s", Ty::Any, Lit::None)
    ]
);
macro_rules! repr_op {
    ($id:ident,$class:literal,$kind:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".__repr__"),
            concat!("sympy.physics.mechanics.actuator.", $class, ".__repr__"),
            $class,
            &[pos("self", Ty::Any)],
            Ty::Any,
            |c, a| display(c, &a.value(0), $kind),
        )
        .borrow_objects();
    };
}
repr_op!(FORCE_REPR, "ForceActuator", "force");
repr_op!(SPRING_REPR, "LinearSpring", "spring");
repr_op!(DAMPER_REPR, "LinearDamper", "damper");
repr_op!(TORQUE_REPR, "TorqueActuator", "torque");
repr_op!(DUFFING_REPR, "DuffingSpring", "duffing");
repr_op!(FRICTION_REPR, "CoulombKineticFriction", "friction");
pub static TORQUE_LOADS: Op = Op::method(
    "TorqueActuator.to_loads",
    "sympy.physics.mechanics.actuator.TorqueActuator.to_loads",
    "TorqueActuator",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| loads(c, &a.value(0), true),
)
.borrow_objects();
pub static PIN: Op = Op::method(
    "TorqueActuator.at_pin_joint",
    "sympy.physics.mechanics.actuator.TorqueActuator.at_pin_joint",
    "TorqueActuator",
    &[
        pos("cls", Ty::Any),
        pos("torque", Ty::Any),
        pos("pin_joint", Ty::Any),
    ],
    Ty::Any,
    |c, a| pin(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects()
.classmethod();
macro_rules! immutable {
    ($name:literal) => {
        Property {
            name: $name,
            get: |c, v| attr::get(c, v, concat!("_", $name)),
            set: Some(|c, v, x| set(c, v, x, $name)),
        }
    };
}
macro_rules! readonly {
    ($name:literal) => {
        Property {
            name: $name,
            get: |c, v| attr::get(c, v, concat!("_", $name)),
            set: None,
        }
    };
}
macro_rules! force_prop {
    ($kind:literal,$setter:expr) => {
        Property {
            name: "force",
            get: |c, v| force(c, v, $kind),
            set: Some($setter),
        }
    };
}
pub static FORCE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.actuator.ForceActuator",
    name: "ForceActuator",
    module: "sympy.physics.mechanics.actuator",
    methods: &[&FORCE_INIT, &FORCE_REPR],
    properties: &[immutable!("force"), immutable!("pathway")],
};
pub static SPRING: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.actuator.LinearSpring",
    name: "LinearSpring",
    module: "sympy.physics.mechanics.actuator",
    methods: &[&SPRING_INIT, &SPRING_REPR],
    properties: &[
        immutable!("stiffness"),
        immutable!("equilibrium_length"),
        force_prop!("spring", computed),
    ],
};
pub static DAMPER: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.actuator.LinearDamper",
    name: "LinearDamper",
    module: "sympy.physics.mechanics.actuator",
    methods: &[&DAMPER_INIT, &DAMPER_REPR],
    properties: &[immutable!("damping"), force_prop!("damper", computed)],
};
pub static TORQUE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.actuator.TorqueActuator",
    name: "TorqueActuator",
    module: "sympy.physics.mechanics.actuator",
    methods: &[&TORQUE_INIT, &TORQUE_REPR, &TORQUE_LOADS, &PIN],
    properties: &[
        immutable!("torque"),
        immutable!("axis"),
        immutable!("target_frame"),
        immutable!("reaction_frame"),
    ],
};
pub static DUFFING: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.actuator.DuffingSpring",
    name: "DuffingSpring",
    module: "sympy.physics.mechanics.actuator",
    methods: &[&DUFFING_INIT, &DUFFING_REPR],
    properties: &[
        immutable!("linear_stiffness"),
        immutable!("nonlinear_stiffness"),
        immutable!("pathway"),
        immutable!("equilibrium_length"),
        force_prop!("duffing", |c, v, x| set(c, v, x, "force")),
    ],
};
pub static FRICTION: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.actuator.CoulombKineticFriction",
    name: "CoulombKineticFriction",
    module: "sympy.physics.mechanics.actuator",
    methods: &[&FRICTION_INIT, &FRICTION_REPR],
    properties: &[
        readonly!("mu_k"),
        readonly!("mu_s"),
        readonly!("f_n"),
        readonly!("sigma"),
        readonly!("v_s"),
        force_prop!("friction", computed),
    ],
};
static FORCE_SHAPE: Shape = Shape {
    class: &FORCE,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static TORQUE_SHAPE: Shape = Shape {
    class: &TORQUE,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static SPRING_SHAPE: Shape = Shape {
    class: &SPRING,
    mro: &[&FORCE, &BASE],
    layout: Layout::Dict,
};
static DAMPER_SHAPE: Shape = Shape {
    class: &DAMPER,
    mro: &[&FORCE, &BASE],
    layout: Layout::Dict,
};
static DUFFING_SHAPE: Shape = Shape {
    class: &DUFFING,
    mro: &[&FORCE, &BASE],
    layout: Layout::Dict,
};
static FRICTION_SHAPE: Shape = Shape {
    class: &FRICTION,
    mro: &[&FORCE, &BASE],
    layout: Layout::Dict,
};
macro_rules! concrete {
    ($id:ident,$class:ident) => {
        static $id: ClassAttrs = ClassAttrs {
            class: &$class,
            attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
        };
    };
}
concrete!(FORCE_ATTRS, FORCE);
concrete!(TORQUE_ATTRS, TORQUE);
concrete!(SPRING_ATTRS, SPRING);
concrete!(DAMPER_ATTRS, DAMPER);
concrete!(DUFFING_ATTRS, DUFFING);
concrete!(FRICTION_ATTRS, FRICTION);
pub static SET: Op = Op::function(
    "_slim_ph5_act_set",
    "sympy_bela._runtime._slim_ph5_act_set",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Any),
        pos("name", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        set(c, &a.value(0), a.value(1), &c.string(&a.value(2), "name")?)?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static COMPUTED: Op = Op::function(
    "_slim_ph5_act_computed",
    "sympy_bela._runtime._slim_ph5_act_computed",
    &[],
    Ty::Any,
    |c, _| {
        computed(c, &Value::None, Value::None)?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static FORCE_VALUE: Op = Op::function(
    "_slim_ph5_act_force",
    "sympy_bela._runtime._slim_ph5_act_force",
    &[pos("self", Ty::Any), pos("kind", Ty::Str)],
    Ty::Any,
    |c, a| force(c, &a.value(0), &c.string(&a.value(1), "kind")?),
)
.borrow_objects();
crate::register_ops! {FORCE_INIT,SPRING_INIT,DAMPER_INIT,TORQUE_INIT,DUFFING_INIT,FRICTION_INIT,FORCE_REPR,SPRING_REPR,DAMPER_REPR,TORQUE_REPR,DUFFING_REPR,FRICTION_REPR,TORQUE_LOADS,PIN,SET,COMPUTED,FORCE_VALUE,}
crate::register_classes! {FORCE,SPRING,DAMPER,TORQUE,DUFFING,FRICTION,}
crate::register_shapes! {FORCE_SHAPE,TORQUE_SHAPE,SPRING_SHAPE,DAMPER_SHAPE,DUFFING_SHAPE,FRICTION_SHAPE,}
crate::register_class_attrs! {FORCE_ATTRS,TORQUE_ATTRS,SPRING_ATTRS,DAMPER_ATTRS,DUFFING_ATTRS,FRICTION_ATTRS,}
