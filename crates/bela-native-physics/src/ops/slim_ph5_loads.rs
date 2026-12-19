//! INACTIVE PREPARATION: force/torque tuple ownership and load policy.
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{attr, base, list, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::ops::load_base_object::LOAD_BASE;
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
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
fn load_class(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let spec = match name {
        "Force" => &FORCE,
        "Torque" => &TORQUE,
        "LoadBase" => &LOAD_BASE,
        _ => unreachable!(),
    };
    base::global_value(
        c,
        "sympy.physics.mechanics.loads",
        name,
        Value::ClassIdentity(spec.identity()),
    )
}
fn is_body(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let class = base::global_value(
        c,
        "sympy.physics.mechanics.body_base",
        "BodyBase",
        Value::ClassIdentity(crate::ops::slim_ph5_body::BASE.identity()),
    )?;
    c.host.instance_of(value, &class)
}
fn new(c: &Ctx<'_>, a: &Args, torque: bool) -> Result<Value> {
    let (field, want, loc_error, vec_error) = if torque {
        (
            "frame",
            "ReferenceFrame",
            "Torque location should be a ReferenceFrame.",
            "Torque vector should be a Vector.",
        )
    } else {
        (
            "masscenter",
            "Point",
            "Force location should be a Point.",
            "Force vector should be a Vector.",
        )
    };
    let mut location = a.value(1);
    if is_body(c, &location)? {
        location = attr::get(c, &location, field)?;
    }
    if !c.host.instance_of(&location, &vector_class(c, want)?)? {
        return Err(Error::Type(loc_error.into()).into());
    }
    let vector = a.value(2);
    if !c.host.instance_of(&vector, &vector_class(c, "Vector")?)? {
        return Err(Error::Type(vec_error.into()).into());
    }
    base::call_on_class(
        c,
        base::Base::Named("builtins", "tuple"),
        "__new__",
        vec![a.value(0), Value::Tuple(vec![location, vector])],
        vec![],
    )
}
fn repr(c: &Ctx<'_>, a: &Args, torque: bool) -> Result<Value> {
    let this = a.value(0);
    let (left, right) = if torque {
        ("frame", "torque")
    } else {
        ("point", "force")
    };
    let class = attr::get(c, &this, "__class__")?;
    let class_name = c.string(&attr::get(c, &class, "__name__")?, "__name__")?;
    let l = c.host.to_str(&attr::get(c, &this, left)?)?;
    let r = c.host.to_str(&attr::get(c, &this, right)?)?;
    Ok(Value::str(&format!(
        "{class_name}({left}={l}, {right}={r})"
    )))
}
fn gravity(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let out = list::new(Vec::new());
    for body in &a.varargs {
        if !is_body(c, body)? {
            return Err(
                Error::Type(format!("{} is not a body type", c.host.type_repr(body))).into(),
            );
        }
        let factory = load_class(c, "Force")?;
        let center = attr::get(c, body, "masscenter")?;
        let mass = attr::get(c, body, "mass")?;
        let force = raw_ops::binary(c, Arith::Mul, &mass, &a.value(0))?;
        let load = base::construct(c, &factory, vec![center, force], vec![])?;
        // No list guard spans construction or callbacks.
        attr::call(c, &Value::Shared(out.object()), "append", vec![load])?;
    }
    Ok(Value::Shared(out.object()))
}
fn parse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let load = a.value(0);
    if c.host.instance_of(&load, &load_class(c, "LoadBase")?)? {
        return Ok(load);
    }
    if c.host.builtin_type_is(&load, "tuple", false)? {
        if slot::len(c, &load)? != 2 {
            return Err(Error::InvalidArgument(format!(
                "Load {} should have a length of 2.",
                c.host.to_str(&load)?
            ))
            .into());
        }
        let location = slot::get_item(c, &load, &Value::int(0))?;
        let name = if c.host.instance_of(&location, &vector_class(c, "Point")?)? {
            "Force"
        } else if c
            .host
            .instance_of(&location, &vector_class(c, "ReferenceFrame")?)?
        {
            "Torque"
        } else {
            return Err(Error::InvalidArgument(format!("Load not recognized. The load location {} should either be a Point or a ReferenceFrame.", c.host.to_str(&location)?)).into());
        };
        let factory = load_class(c, name)?;
        let vector = slot::get_item(c, &load, &Value::int(1))?;
        return base::construct(c, &factory, vec![location, vector], vec![]);
    }
    Err(Error::Type(format!(
        "Load type {} not recognized as a load. It should be a Force, Torque or tuple.",
        c.host.type_repr(&load)
    ))
    .into())
}
pub static FORCE_NEW: Op = Op::method(
    "Force.__new__",
    "sympy.physics.mechanics.loads.Force.__new__",
    "Force",
    &[
        pos("cls", Ty::Any),
        pos("point", Ty::Any),
        pos("force", Ty::Any),
    ],
    Ty::Any,
    |c, a| new(c, a, false),
)
.borrow_objects()
.staticmethod();
pub static TORQUE_NEW: Op = Op::method(
    "Torque.__new__",
    "sympy.physics.mechanics.loads.Torque.__new__",
    "Torque",
    &[
        pos("cls", Ty::Any),
        pos("frame", Ty::Any),
        pos("torque", Ty::Any),
    ],
    Ty::Any,
    |c, a| new(c, a, true),
)
.borrow_objects()
.staticmethod();
pub static FORCE_REPR: Op = Op::method(
    "Force.__repr__",
    "sympy.physics.mechanics.loads.Force.__repr__",
    "Force",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| repr(c, a, false),
)
.borrow_objects();
pub static TORQUE_REPR: Op = Op::method(
    "Torque.__repr__",
    "sympy.physics.mechanics.loads.Torque.__repr__",
    "Torque",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| repr(c, a, true),
)
.borrow_objects();
pub static GRAVITY: Op = Op::function(
    "gravity",
    "sympy.physics.mechanics.loads.gravity",
    &[pos("acceleration", Ty::Any), varargs("bodies", Ty::Any)],
    Ty::Any,
    gravity,
)
.source_documentation(Some("\nReturns a list of gravity forces given the acceleration\ndue to gravity and any number of particles or rigidbodies.\n\nExample\n=======\n\n>>> from sympy.physics.mechanics import ReferenceFrame, Particle, RigidBody\n>>> from sympy.physics.mechanics.loads import gravity\n>>> from sympy import symbols\n>>> N = ReferenceFrame('N')\n>>> g = symbols('g')\n>>> P = Particle('P')\n>>> B = RigidBody('B')\n>>> gravity(g*N.y, P, B)\n[(P_masscenter, P_mass*g*N.y),\n (B_masscenter, B_mass*g*N.y)]\n\n"))
.borrow_objects();
pub static PARSE: Op = Op::function(
    "_slim_ph5_parse_load",
    "sympy_bela._runtime._slim_ph5_parse_load",
    &[pos("load", Ty::Any)],
    Ty::Any,
    parse,
)
.borrow_objects();
pub static FORCE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.loads.Force",
    name: "Force",
    module: "sympy.physics.mechanics.loads",
    methods: &[&FORCE_NEW, &FORCE_REPR],
    properties: &[
        Property {
            name: "point",
            get: |c, v| attr::get(c, v, "location"),
            set: None,
        },
        Property {
            name: "force",
            get: |c, v| attr::get(c, v, "vector"),
            set: None,
        },
    ],
};
pub static TORQUE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.loads.Torque",
    name: "Torque",
    module: "sympy.physics.mechanics.loads",
    methods: &[&TORQUE_NEW, &TORQUE_REPR],
    properties: &[
        Property {
            name: "frame",
            get: |c, v| attr::get(c, v, "location"),
            set: None,
        },
        Property {
            name: "torque",
            get: |c, v| attr::get(c, v, "vector"),
            set: None,
        },
    ],
};
static FORCE_SHAPE: Shape = Shape {
    class: &FORCE,
    mro: &[&LOAD_BASE],
    layout: Layout::TupleSubclass {
        typename: "LoadBase",
        fields: &["location", "vector"],
        dict: true,
    },
};
static TORQUE_SHAPE: Shape = Shape {
    class: &TORQUE,
    mro: &[&LOAD_BASE],
    layout: Layout::TupleSubclass {
        typename: "LoadBase",
        fields: &["location", "vector"],
        dict: true,
    },
};
crate::register_classes! { FORCE, TORQUE, }
crate::register_shapes! { FORCE_SHAPE, TORQUE_SHAPE, }
crate::register_ops! { FORCE_NEW, TORQUE_NEW, FORCE_REPR, TORQUE_REPR, GRAVITY, PARSE, }
