//! Canonical mechanics body owners; fields are the real live instance dict.
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::object::{attr, base, list};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::physics_vector_records::vector_functions::product;
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

pub fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn point_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        "sympy.physics.vector",
        "Point",
        Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
    )
}
struct BodyStore<'a, 'h> {
    c: &'a Ctx<'h>,
    this: Value,
}
impl bela_physics::mechanics::body_state::Store for BodyStore<'_, '_> {
    type Value = Value;
    type Error = crate::NativeError;
    fn set(&mut self, field: &'static str, value: Value) -> Result<()> {
        attr::set(self.c, &self.this, field, value)
    }
    fn default_mass(&mut self, name: &Value) -> Result<Value> {
        let symbol = base::global_value(self.c, "sympy", "Symbol", Value::Builtin("_ph5_symbol"))?;
        let name = self.c.host.to_str(name)?;
        let name = format!("{name}_mass");
        if matches!(symbol, Value::Builtin("_ph5_symbol")) {
            Ok(Value::Expr(self.c.core.symbol(&name)))
        } else {
            base::construct(self.c, &symbol, vec![Value::str(&name)], vec![])
        }
    }
    fn default_center(&mut self, name: &Value) -> Result<Value> {
        let point = base::global_value(
            self.c,
            "sympy.physics.vector.point",
            "Point",
            Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
        )?;
        let name = self.c.host.to_str(name)?;
        base::construct(
            self.c,
            &point,
            vec![Value::str(&format!("{name}_masscenter"))],
            vec![],
        )
    }
    fn zero(&mut self) -> Value {
        Value::int(0)
    }
    fn points(&mut self) -> Value {
        Value::Shared(list::new(Vec::new()).object())
    }
}
fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.value(1);
    if !c.host.builtin_type_is(&name, "str", false)? {
        return Err(Error::Type("Supply a valid name.".into()).into());
    }
    let center = a.value(2);
    let mass = a.value(3);
    bela_physics::mechanics::body_state::initialize(
        &mut BodyStore {
            c,
            this: a.value(0),
        },
        name,
        if none(c, &center) { None } else { Some(center) },
        if none(c, &mass) { None } else { Some(mass) },
    )?;
    Ok(Value::None)
}
fn set_mass(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    attr::set(c, this, "_mass", c.sympify(&value)?)
}
fn set_energy(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    attr::set(c, this, "_potential_energy", c.sympify(&value)?)
}
fn set_center(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    if !c.host.instance_of(&value, &point_class(c)?)? {
        return Err(Error::Type("The body's center of mass must be a Point object.".into()).into());
    }
    attr::set(c, this, "_masscenter", value)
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
pub static BASE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.body_base.BodyBase",
    name: "BodyBase",
    module: "sympy.physics.mechanics.body_base",
    properties: &[
        field!("name", "_name", None),
        field!("mass", "_mass", Some(set_mass)),
        field!("masscenter", "_masscenter", Some(set_center)),
        field!("potential_energy", "_potential_energy", Some(set_energy)),
    ],
    methods: &[&BASE_INIT],
};
pub static PARTICLE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.particle.Particle",
    name: "Particle",
    module: "sympy.physics.mechanics.particle",
    properties: &[field!("point", "_masscenter", Some(set_center))],
    methods: &[&PARTICLE_INIT, &ANGULAR, &KINETIC, &PARALLEL],
};
static PARTICLE_SHAPE: Shape = Shape {
    class: &PARTICLE,
    mro: &[&BASE],
    layout: Layout::Dict,
};
pub static BASE_INIT: Op = Op::method(
    "BodyBase.__init__",
    "sympy.physics.mechanics.body_base.BodyBase.__init__",
    "BodyBase",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        opt("masscenter", Ty::Any, Lit::None),
        opt("mass", Ty::Any, Lit::None),
    ],
    Ty::Any,
    initialize,
)
.borrow_objects();
pub static PARTICLE_INIT: Op = Op::method(
    "Particle.__init__",
    "sympy.physics.mechanics.particle.Particle.__init__",
    "Particle",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        opt("point", Ty::Any, Lit::None),
        opt("mass", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        // An explicit defining class gives both adapters the actual dynamic
        // MRO without retaining a Python frame (or its cold-call super bug).
        base::call_super(
            c,
            &this,
            base::Base::Native(&PARTICLE),
            "__init__",
            vec![a.value(1), a.value(2), a.value(3)],
            vec![],
        )
    },
)
.borrow_objects();

fn velocity(c: &Ctx<'_>, this: &Value, frame: Value) -> Result<Value> {
    attr::call(c, &attr::get(c, this, "point")?, "vel", vec![frame])
}
pub static ANGULAR: Op = Op::method(
    "Particle.angular_momentum",
    "sympy.physics.mechanics.particle.Particle.angular_momentum",
    "Particle",
    &[
        pos("self", Ty::Any),
        pos("point", Ty::Any),
        pos("frame", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let position = attr::call(
            c,
            &attr::get(c, &this, "point")?,
            "pos_from",
            vec![a.value(1)],
        )?;
        let mass = attr::get(c, &this, "mass")?;
        let momentum = raw_ops::binary(c, Arith::Mul, &mass, &velocity(c, &this, a.value(2))?)?;
        product(c, &position, &momentum, "cross")
    },
)
.borrow_objects();
pub static KINETIC: Op = Op::method(
    "Particle.kinetic_energy",
    "sympy.physics.mechanics.particle.Particle.kinetic_energy",
    "Particle",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let s = base::global_value(c, "sympy", "S", Value::Builtin("S"))?;
        let half = attr::get(c, &s, "Half")?;
        let mass = attr::get(c, &this, "mass")?;
        let factor = raw_ops::binary(c, Arith::Mul, &half, &mass)?;
        let left = velocity(c, &this, a.value(1))?;
        let right = velocity(c, &this, a.value(1))?;
        raw_ops::binary(c, Arith::Mul, &factor, &product(c, &left, &right, "dot")?)
    },
)
.borrow_objects();
pub fn point_inertia(c: &Ctx<'_>, mass: &Value, position: &Value, frame: &Value) -> Result<Value> {
    let x = attr::get(c, frame, "x")?;
    let y = attr::get(c, frame, "y")?;
    let z = attr::get(c, frame, "z")?;
    let xx = product(c, &x, &x, "outer")?;
    let yy = product(c, &y, &y, "outer")?;
    let xy = raw_ops::binary(c, Arith::Add, &xx, &yy)?;
    let zz = product(c, &z, &z, "outer")?;
    let unit = raw_ops::binary(c, Arith::Add, &xy, &zz)?;
    let dot = attr::call(c, position, "dot", vec![position.clone()])?;
    let scaled = raw_ops::binary(c, Arith::Mul, &unit, &dot)?;
    let outer = product(c, position, position, "outer")?;
    raw_ops::binary(
        c,
        Arith::Mul,
        mass,
        &raw_ops::binary(c, Arith::Sub, &scaled, &outer)?,
    )
}
pub static PARALLEL: Op = Op::method(
    "Particle.parallel_axis",
    "sympy.physics.mechanics.particle.Particle.parallel_axis",
    "Particle",
    &[
        pos("self", Ty::Any),
        pos("point", Ty::Any),
        pos("frame", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let mass = attr::get(c, &this, "mass")?;
        let position = attr::call(
            c,
            &attr::get(c, &this, "point")?,
            "pos_from",
            vec![a.value(1)],
        )?;
        point_inertia(c, &mass, &position, &a.value(2))
    },
)
.borrow_objects();
pub static SET: Op = Op::function(
    "_slim_ph5_body_set",
    "sympy_bela._runtime._slim_ph5_body_set",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Any),
        pos("kind", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        let kind = c.string(&a.value(2), "kind")?;
        match kind.as_str() {
            "mass" => set_mass(c, &a.value(0), a.value(1))?,
            "masscenter" => set_center(c, &a.value(0), a.value(1))?,
            "potential_energy" => set_energy(c, &a.value(0), a.value(1))?,
            _ => return Err(Error::InvalidArgument(format!("unknown body field {kind}")).into()),
        }
        Ok(Value::None)
    },
)
.borrow_objects();
static BASE_ATTRS: ClassAttrs = ClassAttrs {
    class: &BASE,
    attrs: &[("__abstractmethods__", || {
        Value::FrozenSet(
            [
                "angular_momentum",
                "kinetic_energy",
                "linear_momentum",
                "parallel_axis",
            ]
            .into_iter()
            .map(Value::str)
            .collect(),
        )
    })],
};
static PARTICLE_ATTRS: ClassAttrs = ClassAttrs {
    class: &PARTICLE,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_class_attrs! { BASE_ATTRS, PARTICLE_ATTRS, }
crate::register_classes! { BASE, PARTICLE, }
crate::register_shapes! { PARTICLE_SHAPE, }
crate::register_ops! { BASE_INIT, PARTICLE_INIT, ANGULAR, KINETIC, PARALLEL, SET, }
