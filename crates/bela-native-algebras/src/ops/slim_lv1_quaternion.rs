//! Quaternion tuple adapters formerly implemented in bela-py. Algebra stays
//! in bela-algebras; conversion precedes the original detached math region.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_algebras::prelude::*;
use bela_algebras::{Operand, Quaternion};
use bela_algebras::quaternion::Rotation;
use bela_core::{Error, Expr};

fn none(c: &Ctx<'_>, v: &Value) -> bool { v.is_none() || c.host.same_object(v, &Value::None) }
fn components<const N: usize>(c: &Ctx<'_>, v: &Value, message: &str) -> Result<[Expr; N]> {
    let it = crate::object::iter::of(c, v)?;
    let mut values = Vec::new();
    while let Some(value) = c.host.next_item(&it)? { values.push(c.convert(&value)?); }
    values.try_into().map_err(|_| Error::InvalidArgument(message.into()).into())
}
fn quat(c: &Ctx<'_>, v: &Value) -> Result<Quaternion> {
    let parts = c.host.tuple_items(v)?;
    if parts.len() != 3 {
        return Err(Error::InvalidArgument(format!("expected tuple of length 3, but got tuple of length {}", parts.len())).into());
    }
    let real_field = c.host.strict_bool(&parts[1], "real_field")?;
    let [a, b, cc, d] = components(c, &parts[0], "a quaternion has 4 components")?;
    Ok(Quaternion { a, b, c: cc, d, real_field,
        norm: if none(c, &parts[2]) { None } else { Some(c.convert(&parts[2])?) } })
}
fn operand(c: &Ctx<'_>, v: &Value) -> Result<Operand> {
    if c.host.is_tuple(v)? { Ok(Operand::Quat(quat(c, v)?)) }
    else { Ok(Operand::Scalar(c.convert(v)?)) }
}
fn output(q: Quaternion, metadata: bool) -> Value {
    let mut values = vec![Value::Expr(q.a), Value::Expr(q.b), Value::Expr(q.c), Value::Expr(q.d),
        q.norm.map(Value::Expr).unwrap_or(Value::None)];
    if metadata { values.push(Value::Bool(q.real_field)); }
    Value::Tuple(values)
}
fn check(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let components = components(c, &a.value(0), "a quaternion has 4 components")?;
    let norm = a.value(1);
    let norm = if none(c, &norm) { None } else { Some(c.convert(&norm)?) };
    let core = c.core;
    c.detached(|| core.quaternion(components, true, norm))?;
    Ok(Value::None)
}
fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let op = c.string(&a.value(0), "op")?;
    let q = quat(c, &a.value(1))?;
    let other = a.value(2);
    let other = if none(c, &other) { None } else { Some(operand(c, &other)?) };
    let core = c.core;
    let q = match (op.as_str(), other) {
        ("sub", Some(other)) => c.detached(|| core.quaternion_sub(&q, &other))?,
        ("neg", None) => c.detached(|| core.quaternion_neg(&q))?,
        _ => return Err(Error::InvalidArgument(format!("unknown operation {op:?}")).into()),
    };
    Ok(output(q, false))
}
fn unary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let q = quat(c, &a.value(1))?;
    let core = c.core;
    let q = match name.as_str() {
        "index_vector" => c.detached(|| core.quaternion_index_vector(&q))?,
        _ => return Err(Error::InvalidArgument(format!("unknown method {name:?}")).into()),
    };
    Ok(output(q, true))
}
fn power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let q = quat(c, &a.value(0))?;
    let p = c.convert(&a.value(1))?;
    let core = c.core;
    Ok(output(c.detached(|| core.quaternion_pow_cos_sin(&q, &p))?, false))
}
fn from_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let entries = components(c, &a.value(0), "expected the 9 entries of a 3x3 block")?;
    let determinant = c.convert(&a.value(1))?;
    let core = c.core;
    Ok(output(c.detached(|| core.quaternion_from_rotation_matrix(&entries, &determinant))?, false))
}
fn rotate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pin = components(c, &a.value(0), "expected 3 components")?;
    let (q, vector, angle) = (a.value(1), a.value(2), a.value(3));
    let rotation = match (none(c, &q), none(c, &vector), none(c, &angle)) {
        (false, true, true) => Rotation::Quat(quat(c, &q)?),
        (true, false, false) => Rotation::AxisAngle(components(c, &vector, "expected 3 components")?, c.convert(&angle)?),
        _ => return Err(Error::InvalidArgument("give a quaternion or a vector and angle".into()).into()),
    };
    let core = c.core;
    Ok(Value::Tuple(c.detached(|| core.quaternion_rotate_point(&pin, &rotation))?.into_iter().map(Value::Expr).collect()))
}

pub static CHECK: Op = Op::function("_slim_lv1_quat_check", "sympy_bela._runtime._slim_lv1_quat_check",
    &[pos("args", Ty::Any), opt("norm", Ty::Any, Lit::None)], Ty::Any, check).borrow_objects();
pub static ADD: Op = Op::function("_slim_lv1_quat_add", "sympy_bela._runtime._slim_lv1_quat_add",
    &[pos("op", Ty::Str), pos("q", Ty::Any), pos("other", Ty::Any)], Ty::Any, add).borrow_objects();
pub static UNARY: Op = Op::function("_slim_lv1_quat_unary", "sympy_bela._runtime._slim_lv1_quat_unary",
    &[pos("name", Ty::Str), pos("q", Ty::Any)], Ty::Any, unary).borrow_objects();
pub static POWER: Op = Op::function("_slim_lv1_quat_pow_cos_sin", "sympy_bela._runtime._slim_lv1_quat_pow_cos_sin",
    &[pos("q", Ty::Any), pos("p", Ty::Any)], Ty::Any, power).borrow_objects();
pub static MATRIX: Op = Op::function("_slim_lv1_quat_from_rotation_matrix", "sympy_bela._runtime._slim_lv1_quat_from_rotation_matrix",
    &[pos("entries", Ty::Any), pos("det", Ty::Any)], Ty::Any, from_matrix).borrow_objects();
pub static ROTATE: Op = Op::function("_slim_lv1_quat_rotate_point", "sympy_bela._runtime._slim_lv1_quat_rotate_point",
    &[pos("pin", Ty::Any), opt("q", Ty::Any, Lit::None), opt("vector", Ty::Any, Lit::None), opt("angle", Ty::Any, Lit::None)], Ty::Any, rotate).borrow_objects();
crate::register_ops! { CHECK, ADD, UNARY, POWER, MATRIX, ROTATE }
