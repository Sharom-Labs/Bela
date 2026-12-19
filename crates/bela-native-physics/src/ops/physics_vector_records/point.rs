//! Point record operations over shared dictionaries and virtual vector slots.
use super::kinematics::{NativeKin, vector};
use super::{check_frame, check_vector};
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value, raw_ops};
use bela_core::Error;
use bela_physics::vector::point::{self, Theory};

fn check(c: &Ctx<'_>, point: &Value) -> Result<()> {
    let class = base::global_value(
        c,
        "sympy.physics.vector.point",
        "Point",
        Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
    )?;
    if !c.host.instance_of(point, &class)? {
        return Err(Error::Type("A Point must be supplied".into()).into());
    }
    Ok(())
}

pub static CHECK: Op = Op::method(
    "PhysicsPoint._check_point",
    "sympy.physics.vector.point.Point._check_point",
    "PhysicsPoint",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        check(c, &a.value(1))?;
        Ok(Value::None)
    },
)
.borrow_objects();

fn checked_vector(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let value = if c.truthy(&c.host.rich_compare("==", &value, &Value::int(0))?)? {
        vector(c, Value::int(0))?
    } else {
        value
    };
    check_vector(c, &value)?;
    Ok(value)
}

pub static SET_POS: Op = Op::method(
    "Point.set_pos",
    "sympy.physics.vector.point.Point.set_pos",
    "PhysicsPoint",
    &[
        pos("self", Ty::Any),
        pos("otherpoint", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let other = a.value(1);
        let value = checked_vector(c, a.value(2))?;
        attr::call(c, &this, "_check_point", vec![other.clone()])?;
        point::set_pos(&mut NativeKin { c }, &this, &other, value)?;
        Ok(Value::None)
    },
)
.borrow_objects();

fn set_motion(c: &Ctx<'_>, a: &Args, field: &str) -> Result<Value> {
    let value = checked_vector(c, a.value(2))?;
    let frame = a.value(1);
    check_frame(c, &frame)?;
    slot::set_item(c, &attr::get(c, &a.value(0), field)?, frame, value)?;
    Ok(Value::None)
}

pub static SET_VEL: Op = Op::method(
    "Point.set_vel",
    "sympy.physics.vector.point.Point.set_vel",
    "PhysicsPoint",
    &[
        pos("self", Ty::Any),
        pos("frame", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| set_motion(c, a, "_vel_dict"),
)
.borrow_objects();
pub static SET_ACC: Op = Op::method(
    "Point.set_acc",
    "sympy.physics.vector.point.Point.set_acc",
    "PhysicsPoint",
    &[
        pos("self", Ty::Any),
        pos("frame", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| set_motion(c, a, "_acc_dict"),
)
.borrow_objects();
pub static VEL: Op = Op::method(
    "Point.vel",
    "sympy.physics.vector.point.Point.vel",
    "PhysicsPoint",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| {
        let frame = a.value(1);
        check_frame(c, &frame)?;
        point::vel(&mut NativeKin { c }, &a.value(0), &frame)
    },
)
.source_frame();
pub static ACC: Op = Op::method(
    "Point.acc",
    "sympy.physics.vector.point.Point.acc",
    "PhysicsPoint",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| {
        let frame = a.value(1);
        check_frame(c, &frame)?;
        point::acc(&mut NativeKin { c }, &a.value(0), &frame)
    },
)
.borrow_objects();
pub static LOCATE: Op = Op::method(
    "Point.locatenew",
    "sympy.physics.vector.point.Point.locatenew",
    "PhysicsPoint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let name = a.value(1);
        if !c.host.builtin_type_is(&name, "str", false)? {
            return Err(Error::Type("Must supply a valid name".into()).into());
        }
        let value = checked_vector(c, a.value(2))?;
        let class = base::global_value(
            c,
            "sympy.physics.vector.point",
            "Point",
            Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
        )?;
        let next = base::construct(c, &class, vec![name], vec![])?;
        let this = a.value(0);
        attr::call(c, &next, "set_pos", vec![this.clone(), value.clone()])?;
        attr::call(
            c,
            &this,
            "set_pos",
            vec![next.clone(), raw_ops::negate(c, &value)?],
        )?;
        Ok(next)
    },
)
.borrow_objects();

fn theory(c: &Ctx<'_>, a: &Args, which: Result<Theory>) -> Result<Value> {
    let out = a.value(2);
    let fixed = a.value(3);
    check_frame(c, &out)?;
    check_frame(c, &fixed)?;
    let this = a.value(0);
    let other = a.value(1);
    attr::call(c, &this, "_check_point", vec![other.clone()])?;
    point::theory(&mut NativeKin { c }, &this, &other, &out, &fixed, which?)
}

macro_rules! theory_op {
    ($static:ident, $name:literal, $qualified:literal, $out:literal, $fixed:literal, $which:expr) => {
        pub static $static: Op = Op::method(
            $name,
            $qualified,
            "PhysicsPoint",
            &[
                pos("self", Ty::Any),
                pos("otherpoint", Ty::Any),
                pos($out, Ty::Any),
                pos($fixed, Ty::Any),
            ],
            Ty::Any,
            |c, a| theory(c, a, Ok($which)),
        )
        .borrow_objects();
    };
}
theory_op!(
    V1,
    "Point.v1pt_theory",
    "sympy.physics.vector.point.Point.v1pt_theory",
    "outframe",
    "interframe",
    Theory::V1
);
theory_op!(
    V2,
    "Point.v2pt_theory",
    "sympy.physics.vector.point.Point.v2pt_theory",
    "outframe",
    "fixedframe",
    Theory::V2
);
theory_op!(
    A1,
    "Point.a1pt_theory",
    "sympy.physics.vector.point.Point.a1pt_theory",
    "outframe",
    "interframe",
    Theory::A1
);
theory_op!(
    A2,
    "Point.a2pt_theory",
    "sympy.physics.vector.point.Point.a2pt_theory",
    "outframe",
    "fixedframe",
    Theory::A2
);

pub static PARTIAL_VELOCITY: Op = Op::method(
    "Point.partial_velocity",
    "sympy.physics.vector.point.Point.partial_velocity",
    "PhysicsPoint",
    &[
        pos("self", Ty::Any),
        pos("frame", Ty::Any),
        varargs("gen_speeds", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        super::partial_velocity::point(c, &a.value(0), &a.value(1), Value::Tuple(a.varargs.clone()))
    },
)
.borrow_objects();

crate::register_ops! { LEGACY_THEORY, LEGACY_PATH, LEGACY_POSITION, PARTIAL_VELOCITY, CHECK, SET_POS, SET_VEL, SET_ACC, VEL, ACC, LOCATE, V1, V2, A1, A2, }

pub static LEGACY_PATH: Op = Op::function(
    "_slim_ph4_point_path",
    "sympy_bela._sympy_bela._point_path",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("num", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        if c.truthy(&c.host.rich_compare("==", &a.value(2), &Value::int(0))?)? {
            let path = point::point_path(&mut NativeKin { c }, &a.value(0), &a.value(1))?;
            Ok(Value::Shared(crate::object::list::new(path).object()))
        } else {
            c.host.call_operation(
                c,
                &crate::ops::point_position108::PATH,
                vec![a.value(0), a.value(1), a.value(2)],
            )
        }
    },
)
.borrow_objects();

pub static LEGACY_POSITION: Op = Op::function(
    "_slim_ph4_point_position",
    "sympy_bela._sympy_bela._point_position",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| point::pos_from(&mut NativeKin { c }, &a.value(0), &a.value(1)),
)
.borrow_objects();

pub static LEGACY_THEORY: Op = Op::function(
    "_slim_ph4_point_theory",
    "sympy_bela._sympy_bela._point_theory",
    &[
        pos("self", Ty::Any),
        pos("otherpoint", Ty::Any),
        pos("outframe", Ty::Any),
        pos("fixedframe", Ty::Any),
        pos("kind", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        let kind = c.string(&a.value(4), "kind")?;
        let which = match kind.as_str() {
            "v1" => Ok(Theory::V1),
            "v2" => Ok(Theory::V2),
            "a1" => Ok(Theory::A1),
            _ => Ok(Theory::A2),
        };
        theory(c, a, which)
    },
)
.borrow_objects();
