//! Shared joint attachment, coordinate and kinematic policy.
mod coordinates;
mod helpers;
mod initialize;
mod kinematics;
mod leaves;
pub mod metadata;
mod validate;
use crate::object::{attr, base, list, slot};
use crate::{Arith, Ctx, Result, Value, raw_ops};
pub use metadata::*;
use bela_core::Error;
fn none(c: &Ctx<'_>, value: &Value) -> bool {
    crate::ops::slim_ph5_body::none(c, value)
}
fn item(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    slot::get_item(c, value, &Value::int(index as i64))
}
fn native_list(values: Vec<Value>) -> Value {
    Value::Shared(list::new(values).object())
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
fn joint_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        "sympy.physics.mechanics.joint",
        "Joint",
        Value::ClassIdentity(JOINT.identity()),
    )
}
pub(super) fn instance(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    let class = if name == "BodyBase" {
        base::global_value(
            c,
            "sympy.physics.mechanics.body_base",
            "BodyBase",
            Value::ClassIdentity(crate::ops::slim_ph5_body::BASE.identity()),
        )?
    } else {
        vector_class(c, name)?
    };
    c.host.instance_of(value, &class)
}
fn strict_string(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Value::Str(text) = value {
        return Ok(Value::str(text.as_ref()));
    }
    c.host
        .str_arg(value)
        .map(|text| Value::str(&text))
        .ok_or_else(|| {
            Error::Type(format!(
                "'{}' object is not an instance of 'str'",
                c.host.type_name(value)
            ))
            .into()
        })
}
fn cross(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    let factory = base::global_value(
        c,
        "sympy.physics.vector",
        "cross",
        Value::Builtin("_ph5_native_cross"),
    )?;
    if matches!(factory, Value::Builtin("_ph5_native_cross")) {
        attr::call(c, &a, "cross", vec![b])
    } else {
        base::construct(c, &factory, vec![a, b], vec![])
    }
}
fn dynamic_factory(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        "sympy.physics.vector.functions",
        "dynamicsymbols",
        Value::Builtin("_ph5_native_dynamic"),
    )
}
fn invoke_dynamic(c: &Ctx<'_>, factory: &Value, name: String) -> Result<Value> {
    if matches!(factory, Value::Builtin("_ph5_native_dynamic")) {
        let op = &crate::ops::physics_vector::DYNAMICSYMBOLS;
        op.run(
            c,
            &crate::bind::<String>(op, vec![Value::str(&name)], vec![])?,
        )
    } else {
        base::construct(c, factory, vec![Value::str(&name)], vec![])
    }
}
fn time(c: &Ctx<'_>) -> Result<Value> {
    let factory = dynamic_factory(c)?;
    if matches!(factory, Value::Builtin("_ph5_native_dynamic")) {
        crate::ops::physics_vector::time_symbol(c)
    } else {
        attr::get(c, &factory, "_t")
    }
}
fn matrix_list(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph5_native_matrix"))?;
    if matches!(factory, Value::Builtin("_ph5_native_matrix")) {
        let rows = values.len();
        native_matrix(c, rows, if rows == 0 { 0 } else { 1 }, values)
    } else {
        base::construct(c, &factory, vec![native_list(values)], vec![])
    }
}
/// A matrix operation's native result image must acquire mutable ownership
/// before it becomes the source's live Joint state. Runtime results already
/// have their authoritative owner and must remain untouched.
pub(super) fn matrix_owner(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if bela_native_matrix_support::get(&value).is_none() {
        return Ok(value);
    }
    let op = crate::ops::find("_mutable_matrix").expect("native mutable matrix transport");
    op.run(
        c,
        &crate::bind(op, vec![value], std::iter::empty::<(&str, Value)>())?,
    )
}

fn empty(c: &Ctx<'_>) -> Result<Value> {
    let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph5_native_matrix"))?;
    if matches!(factory, Value::Builtin("_ph5_native_matrix")) {
        native_matrix(c, 0, 0, vec![])
    } else {
        base::construct(c, &factory, vec![], vec![])
    }
}
pub(super) fn matrix_dimensions(
    c: &Ctx<'_>,
    rows: usize,
    cols: usize,
    values: Vec<Value>,
) -> Result<Value> {
    let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph5_native_matrix"))?;
    if matches!(factory, Value::Builtin("_ph5_native_matrix")) {
        native_matrix(c, rows, cols, values)
    } else {
        base::construct(
            c,
            &factory,
            vec![
                Value::int(rows as i64),
                Value::int(cols as i64),
                native_list(values),
            ],
            vec![],
        )
    }
}
fn native_matrix(c: &Ctx<'_>, rows: usize, cols: usize, values: Vec<Value>) -> Result<Value> {
    let entries = values
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let matrix = bela_core::matrix_data::Matrix::new(rows, cols, entries);
    Ok(Value::Shared(
        crate::shared::Shared::new(
            "MutableDenseMatrix",
            bela_core::matrix_data::MatrixStorage::new(matrix, true),
        )
        .object(),
    ))
}
use crate::op::{Op, Ty, pos};
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph5_joint_init",
    "sympy_bela._runtime._slim_ph5_joint_init",
    &[pos("self", Ty::Any), pos("values", Ty::Any)],
    Ty::Any,
    |c, a| initialize::run(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static LEAF_CODEC: Op = Op::function(
    "_slim_ph5_joint_leaf_init",
    "sympy_bela._runtime._slim_ph5_joint_leaf_init",
    &[
        pos("self", Ty::Any),
        pos("kind", Ty::Str),
        pos("values", Ty::Any),
    ],
    Ty::Any,
    |c, a| leaves::initialize(c, &a.value(0), &c.string(&a.value(1), "kind")?, &a.value(2)),
)
.borrow_objects();
pub static VALIDATE: Op = Op::function(
    "_slim_ph5_validate_coordinates",
    "sympy_bela._runtime._slim_ph5_validate_coordinates",
    &[
        pos("c", Ty::Any),
        pos("s", Ty::Any),
        pos("duplicate", Ty::Any),
        pos("dynamic", Ty::Any),
        pos("a", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        validate::validate(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
        )
    },
)
.borrow_objects();
pub static PROPERTY_CODEC: Op = Op::function(
    "_slim_ph5_joint_leaf_property",
    "sympy_bela._runtime._slim_ph5_joint_leaf_property",
    &[pos("self", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| leaves::property(c, &a.value(0), &c.string(&a.value(1), "name")?),
)
.borrow_objects();
crate::register_ops! {INIT_CODEC,LEAF_CODEC,VALIDATE,PROPERTY_CODEC,}

/// Matrix constructor transport for the shared joints-method consumer.
pub(super) fn matrix_value(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph5_native_matrix"))?;
    if matches!(factory, Value::Builtin("_ph5_native_matrix")) {
        let iterator = c.host.iterator(&value)?;
        let mut values = Vec::new();
        while let Some(value) = c.host.next_object(&iterator)? {
            values.push(value);
        }
        let rows = values.len();
        native_matrix(c, rows, if rows == 0 { 0 } else { 1 }, values)
    } else {
        base::construct(c, &factory, vec![value], vec![])
    }
}
