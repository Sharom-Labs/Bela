//! Point position composition and its actual mutable graph dictionaries.
use crate::object::class::ClassSpec;
use crate::object::{attr, base, compare, dict, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::ops::physics_vector_records::point as motion;
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

const HOME: &str = "sympy.physics.vector.point";

pub static POINT_POS_FROM: Op = Op::method(
    "Point.pos_from",
    "sympy.physics.vector.point.Point.pos_from",
    "PhysicsPoint",
    &[pos("self", Ty::Any), pos("otherpoint", Ty::Any)],
    Ty::Any,
    position,
)
.borrow_objects();

fn position(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector = base::global_value(
        c,
        HOME,
        "Vector",
        Value::ClassIdentity(super::physics_vector_owner108::CLASS.identity()),
    )?;
    let mut out = base::construct(c, &vector, vec![Value::int(0)], vec![])?;
    let path = attr::call(
        c,
        &a.value(0),
        "_pdict_list",
        vec![a.value(1), Value::int(0)],
    )?;
    let length = c.host.len_object(&path)?;
    for index in 0..length.saturating_sub(1) {
        let point = slot::get_item(c, &path, &Value::int(index as i64))?;
        let positions = attr::get(c, &point, "_pos_dict")?;
        let neighbor = slot::get_item(c, &path, &Value::int((index + 1) as i64))?;
        let edge = slot::get_item(c, &positions, &neighbor)?;
        out = if let Some(value) = c.host.inplace_operator("+", &out, &edge)? {
            value
        } else {
            raw_ops::binary(c, Arith::Add, &out, &edge)?
        };
    }
    Ok(out)
}

struct PointStore<'a, 'host> {
    context: &'a Ctx<'host>,
    this: Value,
}

impl bela_physics::vector::point::state::Store for PointStore<'_, '_> {
    type Value = Value;
    type Error = crate::NativeError;

    fn dictionary(&mut self) -> Result<Value> {
        Ok(Value::Shared(dict::new(dict::Flavor::Dict).object()))
    }

    fn list(&mut self, values: Vec<Value>) -> Result<Value> {
        Ok(Value::Shared(list::new(values).object()))
    }

    fn set(&mut self, name: &'static str, value: Value) -> Result<()> {
        attr::set(self.context, &self.this, name, value)
    }
}

pub static INIT: Op = Op::method(
    "PhysicsPoint.__init__",
    "sympy.physics.vector.point.Point.__init__",
    "PhysicsPoint",
    &[pos("self", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |c, a| {
        bela_physics::vector::point::state::initialize(
            &mut PointStore {
                context: c,
                this: a.value(0),
            },
            a.value(1),
        )?;
        Ok(Value::None)
    },
)
.borrow_objects();

fn equal_path(c: &Ctx<'_>, a: &[Value], b: &[Value]) -> Result<bool> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (x, y) in a.iter().zip(b) {
        if !compare::equal(c, x, y)? {
            return Ok(false);
        }
    }
    Ok(true)
}
fn contains(c: &Ctx<'_>, values: &[Value], value: &Value) -> Result<bool> {
    for item in values {
        if compare::equal(c, item, value)? {
            return Ok(true);
        }
    }
    Ok(false)
}
fn contains_path(c: &Ctx<'_>, values: &[Vec<Value>], value: &[Value]) -> Result<bool> {
    for item in values {
        if equal_path(c, item, value)? {
            return Ok(true);
        }
    }
    Ok(false)
}
fn paths_equal(c: &Ctx<'_>, a: &[Vec<Value>], b: &[Vec<Value>]) -> Result<bool> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (x, y) in a.iter().zip(b) {
        if !equal_path(c, x, y)? {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Source private helper: enumerate simple paths in insertion order, then
/// stable-sort by length. Never canonicalize keys by point name or numeric ID.
fn path(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let number = a.value(2);
    let mut output = vec![vec![this.clone()]];
    let mut old = vec![vec![]];
    while !paths_equal(c, &output, &old)? {
        old = output.clone();
        let mut index = 0;
        while index < output.len() {
            let current = output[index].clone();
            index += 1;
            let last = current.last().expect("a path starts with self");
            let dictionaries = attr::get(c, last, "_pdlist")?;
            let dictionary = slot::get_item(c, &dictionaries, &number)?;
            let keys = attr::call(c, &dictionary, "keys", vec![])?;
            let iterator = iter::of(c, &keys)?;
            while let Some(next) = c.host.next_object(&iterator)? {
                if !contains(c, &current, &next)? {
                    let mut candidate = current.clone();
                    candidate.push(next);
                    if !contains_path(c, &output, &candidate)? {
                        output.push(candidate);
                    }
                }
            }
        }
    }
    for candidate in old {
        if c.truthy(&c.host.rich_compare(
            "!=",
            candidate.last().expect("nonempty path"),
            &other,
        )?)? {
            for index in 0..output.len() {
                if equal_path(c, &output[index], &candidate)? {
                    output.remove(index);
                    break;
                }
            }
        }
    }
    output.sort_by_key(Vec::len);
    if !output.is_empty() {
        return Ok(Value::Shared(list::new(output.remove(0)).object()));
    }
    let message = raw_ops::binary(
        c,
        Arith::Add,
        &Value::str("No Connecting Path found between "),
        &attr::get(c, &other, "name")?,
    )?;
    let message = raw_ops::binary(c, Arith::Add, &message, &Value::str(" and "))?;
    let message = raw_ops::binary(c, Arith::Add, &message, &attr::get(c, &this, "name")?)?;
    Err(Error::InvalidArgument(c.host.to_str(&message)?).into())
}

pub static PATH: Op = Op::method(
    "PhysicsPoint._pdict_list",
    "sympy.physics.vector.point.Point._pdict_list",
    "PhysicsPoint",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("num", Ty::Any),
    ],
    Ty::Any,
    path,
)
.borrow_objects();

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.vector.point.Point",
    name: "Point",
    module: HOME,
    properties: &[],
    methods: &[
        &INIT,
        &PATH,
        &POINT_POS_FROM,
        &motion::CHECK,
        &motion::SET_POS,
        &motion::SET_VEL,
        &motion::SET_ACC,
        &motion::VEL,
        &motion::ACC,
        &motion::LOCATE,
        &motion::PARTIAL_VELOCITY,
        &motion::V1,
        &motion::V2,
        &motion::A1,
        &motion::A2,
        &super::point_display28::POINT_STR,
    ],
};
crate::register_classes! { CLASS, }
crate::register_ops! { INIT, PATH, POINT_POS_FROM, }
