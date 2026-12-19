//! Products, normalization and matrix projection of Vector owners.
use super::{dyadic_products, dyadic_state, kinematics::item, vector_arithmetic, vector_native};
use crate::object::{attr, base, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};

fn make(c: &Ctx<'_>, args: Value) -> Result<Value> {
    let class = match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => class,
        None => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    };
    base::construct(c, &class, vec![args], vec![])
}
fn arithmetic(c: &Ctx<'_>, this: &Value, op: &str, other: &Value) -> Result<Value> {
    vector_arithmetic::arithmetic(c, this, op, other)
}
pub fn extra(c: &Ctx<'_>, this: &Value, op: &str, other: &Value) -> Result<Value> {
    match op {
        "normalize" => {
            let copy = make(c, attr::get(c, this, "args")?)?;
            let magnitude = attr::call(c, this, "magnitude", vec![])?;
            arithmetic(c, &copy, "div", &magnitude)
        }
        "angle" => {
            let a = extra(c, this, "normalize", other)?;
            let b = attr::call(c, other, "normalize", vec![])?;
            let acos = base::global_value(c, "sympy", "acos", Value::Builtin("acos"))?;
            base::construct(c, &acos, vec![arithmetic(c, &a, "dot", &b)?], vec![])
        }
        "matrix" => {
            if let Some(result) = vector_native::to_matrix(c, this, other)? {
                return Ok(result);
            }
            let entries = list::new(Vec::new());
            let cursor = iter::of(c, other)?;
            while let Some(axis) = c.host.next_object(&cursor)? {
                list::append(&entries, arithmetic(c, this, "dot", &axis)?)?;
            }
            let constructor = base::global_value(
                c,
                "sympy",
                "ImmutableMatrix",
                Value::Builtin("ImmutableMatrix"),
            )?;
            let matrix = base::construct(
                c,
                &constructor,
                vec![Value::Shared(entries.object())],
                vec![],
            )?;
            attr::call(c, &matrix, "reshape", vec![Value::int(3), Value::int(1)])
        }
        "cross" => {
            if c.host.instance_of(other, &dyadic_state::class(c)?)? {
                return dyadic_products::vector(c, this, other, op);
            }
            super::check_vector(c, other)?;
            if let Some(result) = vector_native::cross(c, this, other)? {
                return Ok(result);
            }
            let out = list::new(Vec::new());
            let cursor = iter::of(c, &attr::get(c, other, "args")?)?;
            while let Some(pair) = c.host.next_object(&cursor)? {
                let frame = item(c, &pair, 1)?;
                let rhs = make(c, Value::Shared(list::new(vec![pair]).object()))?;
                let axes = [
                    attr::get(c, &frame, "x")?,
                    attr::get(c, &frame, "y")?,
                    attr::get(c, &frame, "z")?,
                ];
                let a = axes
                    .iter()
                    .map(|axis| arithmetic(c, this, "dot", axis))
                    .collect::<Result<Vec<_>>>()?;
                let b = axes
                    .iter()
                    .map(|axis| arithmetic(c, &rhs, "dot", axis))
                    .collect::<Result<Vec<_>>>()?;
                let determinant = |i: usize, j: usize| -> Result<Value> {
                    let left = raw_ops::binary(c, Arith::Mul, &a[i], &b[j])?;
                    let right = raw_ops::binary(c, Arith::Mul, &a[j], &b[i])?;
                    raw_ops::binary(c, Arith::Sub, &left, &right)
                };
                let first = determinant(1, 2)?;
                let second = determinant(2, 0)?;
                let third = determinant(0, 1)?;
                let first = arithmetic(c, &axes[0], "mul", &first)?;
                let second = arithmetic(c, &axes[1], "mul", &second)?;
                let third = arithmetic(c, &axes[2], "mul", &third)?;
                let partial =
                    arithmetic(c, &arithmetic(c, &first, "add", &second)?, "add", &third)?;
                let parts = iter::of(c, &attr::get(c, &partial, "args")?)?;
                while let Some(part) = c.host.next_object(&parts)? {
                    list::append(&out, part)?;
                }
            }
            make(c, Value::Shared(out.object()))
        }
        _ => unreachable!("private vector selector"),
    }
}
pub fn eval(c: &Ctx<'_>, this: &Value, prec: i64) -> Result<Value> {
    if c.host.len_object(&attr::get(c, this, "args")?)? == 0 {
        return Ok(this.clone());
    }
    let out = list::new(Vec::new());
    let kwargs = vec![("n".into(), Value::int(bela_core::prec_to_dps(prec)))];
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(term) = c.host.next_object(&cursor)? {
        let matrix = item(c, &term, 0)?;
        let value = attr::call_kw(c, &matrix, "evalf", vec![], kwargs.clone())?;
        list::append(&out, Value::Tuple(vec![value, item(c, &term, 1)?]))?;
    }
    make(c, Value::Shared(out.object()))
}

pub static NORMALIZE: Op = Op::method(
    "PhysicsVector.normalize",
    "sympy.physics.vector.vector.Vector.normalize",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| extra(c, &a.value(0), "normalize", &Value::None),
)
.source_frame();
pub static MATRIX: Op = Op::method(
    "PhysicsVector.to_matrix",
    "sympy.physics.vector.vector.Vector.to_matrix",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("reference_frame", Ty::Any)],
    Ty::Any,
    |c, a| extra(c, &a.value(0), "matrix", &a.value(1)),
)
.source_frame();
pub static CROSS: Op = Op::method(
    "PhysicsVector.cross",
    "sympy.physics.vector.vector.Vector.cross",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| extra(c, &a.value(0), "cross", &a.value(1)),
)
.source_frame();
pub static EVAL: Op = Op::method(
    "PhysicsVector._eval_evalf",
    "sympy.physics.vector.vector.Vector._eval_evalf",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("prec", Ty::Any)],
    Ty::Any,
    |c, a| eval(c, &a.value(0), a.int(c, 1)?),
)
.source_frame();

pub static XOR: Op = Op::alias(
    &CROSS,
    "PhysicsVector.__xor__",
    "sympy.physics.vector.vector.Vector.__xor__",
    "PhysicsVector",
);

crate::register_ops! { NORMALIZE, MATRIX, CROSS, EVAL, XOR, }
