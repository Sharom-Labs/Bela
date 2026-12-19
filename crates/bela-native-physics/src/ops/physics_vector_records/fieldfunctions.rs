//! Cartesian field calculus over canonical reference-frame owners.
use super::{check_frame, check_vector, kinematics::item, vector_functions};
use crate::object::{attr, base, dict, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, "sympy", name, Value::Builtin(name))
}
fn scalar_zero(c: &Ctx<'_>) -> Result<Value> {
    attr::get(c, &global(c, "S")?, "Zero")
}
fn vector_class(c: &Ctx<'_>) -> Result<Value> {
    match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => Ok(class),
        None => Ok(Value::ClassIdentity(
            crate::ops::physics_vector_owner108::CLASS.identity(),
        )),
    }
}
fn vector_zero(c: &Ctx<'_>) -> Result<Value> {
    base::construct(c, &vector_class(c)?, vec![Value::int(0)], vec![])
}
fn express(c: &Ctx<'_>, value: &Value, frame: &Value) -> Result<Value> {
    vector_functions::express(c, value, frame, &Value::None, true)
}
fn equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare("==", left, right)?)
}
fn coordinate(c: &Ctx<'_>, frame: &Value, index: usize) -> Result<Value> {
    slot::get_item(c, frame, &Value::int(index as i64))
}
fn scalar_diff(c: &Ctx<'_>, value: &Value, frame: &Value, index: usize) -> Result<Value> {
    let diff = global(c, "diff")?;
    base::construct(
        c,
        &diff,
        vec![value.clone(), coordinate(c, frame, index)?],
        vec![],
    )
}
pub fn field(c: &Ctx<'_>, field: &Value, frame: &Value, kind: &str) -> Result<Value> {
    if kind == "gradient" {
        check_frame(c, frame)?;
        let mut result = vector_zero(c)?;
        let scalar = express(c, field, frame)?;
        let cursor = iter::of(c, frame)?;
        let mut index = 0;
        loop {
            let axis = c.host.next_object(&cursor);
            if matches!(axis, Ok(None)) {
                break;
            }
            let derivative = scalar_diff(c, &scalar, frame, index)?;
            let axis = axis?.expect("non-exhausted frame iterator");
            let value = raw_ops::binary(c, Arith::Mul, &derivative, &axis)?;
            result = raw_ops::binary(c, Arith::Add, &result, &value)?;
            index += 1;
        }
        return Ok(result);
    }
    check_vector(c, field)?;
    if equal(c, field, &Value::int(0))? {
        return if kind == "curl" {
            vector_zero(c)
        } else {
            scalar_zero(c)
        };
    }
    let field = express(c, field, frame)?;
    let components = ["x", "y", "z"]
        .iter()
        .map(|axis| attr::call(c, &field, "dot", vec![attr::get(c, frame, axis)?]))
        .collect::<Result<Vec<_>>>()?;
    if kind == "divergence" {
        let mut result = scalar_zero(c)?;
        for (index, value) in components.iter().enumerate() {
            let derivative = scalar_diff(c, value, frame, index)?;
            result = raw_ops::binary(c, Arith::Add, &result, &derivative)?;
        }
        Ok(result)
    } else {
        let mut result = vector_zero(c)?;
        for (j, k, axis) in [(1, 2, "x"), (2, 0, "y"), (0, 1, "z")] {
            let left = scalar_diff(c, &components[k], frame, j)?;
            let right = scalar_diff(c, &components[j], frame, k)?;
            let coefficient = raw_ops::binary(c, Arith::Sub, &left, &right)?;
            let value = raw_ops::binary(c, Arith::Mul, &coefficient, &attr::get(c, frame, axis)?)?;
            result = raw_ops::binary(c, Arith::Add, &result, &value)?;
        }
        Ok(result)
    }
}
pub fn test(c: &Ctx<'_>, value: &Value, conservative: bool) -> Result<bool> {
    if equal(c, value, &vector_zero(c)?)? {
        return Ok(true);
    }
    let separated = attr::call(c, value, "separate", vec![])?;
    let keys = iter::items(c, &separated)?;
    let frame = item(c, &Value::Shared(list::new(keys).object()), 0)?;
    let value = field(
        c,
        value,
        &frame,
        if conservative { "curl" } else { "divergence" },
    )?;
    let value = attr::call(c, &value, "simplify", vec![])?;
    if conservative {
        equal(c, &value, &vector_zero(c)?)
    } else {
        Ok(c.host.same_object(&value, &scalar_zero(c)?))
    }
}
pub fn potential(c: &Ctx<'_>, value: &Value, frame: &Value) -> Result<Value> {
    if !test(c, value, true)? {
        return Err(Error::InvalidArgument("Field is not conservative".into()).into());
    }
    if equal(c, value, &vector_zero(c)?)? {
        return scalar_zero(c);
    }
    check_frame(c, frame)?;
    let value = express(c, value, frame)?;
    let dimensions = Value::Shared(list::new(iter::items(c, frame)?).object());
    let integrate = global(c, "integrate")?;
    let component = attr::call(c, &value, "dot", vec![item(c, &dimensions, 0)?])?;
    let mut potential = base::construct(
        c,
        &integrate,
        vec![component, coordinate(c, frame, 0)?],
        vec![],
    )?;
    for index in 1..c.host.len_object(&dimensions)? {
        let partial = scalar_diff(c, &potential, frame, index)?;
        let component = attr::call(c, &value, "dot", vec![item(c, &dimensions, index)?])?;
        let correction = raw_ops::binary(c, Arith::Sub, &component, &partial)?;
        let integrate = global(c, "integrate")?;
        let correction = base::construct(
            c,
            &integrate,
            vec![correction, coordinate(c, frame, index)?],
            vec![],
        )?;
        potential = raw_ops::binary(c, Arith::Add, &potential, &correction)?;
    }
    Ok(potential)
}
pub fn difference(
    c: &Ctx<'_>,
    value: &Value,
    frame: &Value,
    point1: &Value,
    point2: &Value,
    origin: &Value,
) -> Result<Value> {
    check_frame(c, frame)?;
    let scalar = if c.host.instance_of(value, &vector_class(c)?)? {
        potential(c, value, frame)?
    } else {
        value.clone()
    };
    let position1 = attr::call(c, point1, "pos_from", vec![origin.clone()])?;
    let p1 = express(c, &position1, frame)?;
    let position2 = attr::call(c, point2, "pos_from", vec![origin.clone()])?;
    let p2 = express(c, &position2, frame)?;
    let s1 = dict::new(dict::Flavor::Dict);
    let s2 = dict::new(dict::Flavor::Dict);
    let cursor = iter::of(c, frame)?;
    let mut index = 0;
    while let Some(axis) = c.host.next_object(&cursor)? {
        let key = coordinate(c, frame, index)?;
        let component = attr::call(c, &axis, "dot", vec![p1.clone()])?;
        dict::set_item(c, &s1, key, component)?;
        let key = coordinate(c, frame, index)?;
        let component = attr::call(c, &axis, "dot", vec![p2.clone()])?;
        dict::set_item(c, &s2, key, component)?;
        index += 1;
    }
    let left = attr::call(c, &scalar, "subs", vec![Value::Shared(s2.object())])?;
    let right = attr::call(c, &scalar, "subs", vec![Value::Shared(s1.object())])?;
    raw_ops::binary(c, Arith::Sub, &left, &right)
}

macro_rules! derivative {
    ($id:ident, $name:literal, $argument:literal) => {
        pub static $id: Op = Op::function(
            concat!("physics.vector.", $name),
            concat!("sympy.physics.vector.fieldfunctions.", $name),
            &[pos($argument, Ty::Any), pos("frame", Ty::Any)],
            Ty::Any,
            |c, a| field(c, &a.value(0), &a.value(1), $name),
        )
        .bind_policy(crate::op::BindPolicy {
            diagnostic_name: Some($name),
        })
        .borrow_objects();
    };
}
derivative!(CURL, "curl", "vect");
derivative!(DIVERGENCE, "divergence", "vect");
derivative!(GRADIENT, "gradient", "scalar");
pub static CONSERVATIVE: Op = Op::function(
    "physics.vector.is_conservative",
    "sympy.physics.vector.fieldfunctions.is_conservative",
    &[pos("field", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Bool(test(c, &a.value(0), true)?)),
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("is_conservative"),
})
.borrow_objects();
pub static SOLENOIDAL: Op = Op::function(
    "physics.vector.is_solenoidal",
    "sympy.physics.vector.fieldfunctions.is_solenoidal",
    &[pos("field", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Bool(test(c, &a.value(0), false)?)),
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("is_solenoidal"),
})
.borrow_objects();
pub static POTENTIAL: Op = Op::function(
    "physics.vector.scalar_potential",
    "sympy.physics.vector.fieldfunctions.scalar_potential",
    &[pos("field", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| potential(c, &a.value(0), &a.value(1)),
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("scalar_potential"),
})
.borrow_objects();
pub static DIFFERENCE: Op = Op::function(
    "physics.vector.scalar_potential_difference",
    "sympy.physics.vector.fieldfunctions.scalar_potential_difference",
    &[
        pos("field", Ty::Any),
        pos("frame", Ty::Any),
        pos("point1", Ty::Any),
        pos("point2", Ty::Any),
        pos("origin", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        difference(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
        )
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("scalar_potential_difference"),
})
.borrow_objects();
crate::register_ops! { CURL, DIVERGENCE, GRADIENT, CONSERVATIVE, SOLENOIDAL, POTENTIAL, DIFFERENCE, }
