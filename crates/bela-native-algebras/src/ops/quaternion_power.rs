//! Quaternion powers, inverse and conjugation through live caller protocols.

use super::quaternion_wrappers11::{global, math_argument};
use crate::object::{attr, base, class, instance, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value, raw_ops};
use bela_core::{Error, Integer};

static AS_INT: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("as_int");
pub static QUATERNION_POW: Op = Op::method(
    "Quaternion.pow",
    "sympy.algebras.quaternion.Quaternion.pow",
    "Quaternion",
    &[pos("self", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    power,
)
.borrow_objects();
pub static QUATERNION_INVERSE: Op = Op::method(
    "Quaternion.inverse",
    "sympy.algebras.quaternion.Quaternion.inverse",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    inverse,
)
.borrow_objects();
pub static QUATERNION_EVAL_CONJUGATE: Op = Op::method(
    "Quaternion._eval_conjugate",
    "sympy.algebras.quaternion.Quaternion._eval_conjugate",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| conjugate(c, a.value(0)),
)
.borrow_objects();

pub fn constructor(c: &Ctx<'_>) -> Result<Value> {
    global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )
}
pub fn conjugate(c: &Ctx<'_>, q: Value) -> Result<Value> {
    let cls = constructor(c)?;
    let mut parts = vec![attr::get(c, &q, "a")?];
    for name in ["b", "c", "d"] {
        parts.push(raw_ops::negate(
            c,
            &math_argument(c, attr::get(c, &q, name)?)?,
        )?);
    }
    let norm = attr::get(c, &q, "_norm")?;
    base::construct(c, &cls, parts, vec![("norm".into(), norm)])
}
pub fn inverse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let q = a.value(0);
    if !c.truthy(&attr::call(c, &q, "norm", vec![])?)? {
        return Err(Error::InvalidArgument(
            "Cannot compute inverse for a quaternion with zero norm".into(),
        )
        .into());
    }
    let value = base::call_global(
        c,
        "sympy.algebras.quaternion",
        "conjugate",
        vec![q.clone()],
        vec![],
        |c, values| conjugate(c, values[0].clone()),
    )?;
    let norm = attr::call(c, &q, "norm", vec![])?;
    let square = raw_ops::square(c, &math_argument(c, norm)?)?;
    let reciprocal = c.host.div(c.core, &Value::int(1), &square)?;
    super::quaternion_mul::multiply(c, value, reciprocal)
}
pub fn in_place(c: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    if c.host.exports_containers() {
        if let Some(value) = c.host.inplace_operator("*", &left, &right)? {
            return Ok(value);
        }
    } else if let Some(state) = instance::of(&left)
        && class::find_method(instance::spec(&state)?, "__imul__").is_some()
        && let Some(value) = slot::inplace(c, "*", &left, &right)?
    {
        return Ok(value);
    }
    super::quaternion_mul::multiply(c, left, right)
}
pub fn power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let converted = base::call_global(
        c,
        "sympy.algebras.quaternion",
        "as_int",
        vec![a.value(1)],
        vec![],
        |c, values| c.host.call_operation(c, &AS_INT, values),
    );
    let converted = match converted {
        Err(error) if c.host.is_value_error(&error) => return Ok(Value::NotImplemented),
        result => result?,
    };
    let mut q = a.value(0);
    let mut p = c.host.int(&converted)?;
    if p.is_negative() {
        q = attr::call(c, &q, "inverse", vec![])?;
        p = p.neg();
    }
    if p == Integer::from(1) {
        return Ok(q);
    }
    let mut result = base::construct(
        c,
        &constructor(c)?,
        [1, 0, 0, 0].map(Value::int).to_vec(),
        vec![],
    )?;
    while p > Integer::from(0) {
        let (half, odd) = p.div_mod_floor(&Integer::from(2));
        if odd != Integer::from(0) {
            result = in_place(c, result, q.clone())?;
        }
        q = in_place(c, q.clone(), q)?;
        p = half;
    }
    Ok(result)
}

crate::register_ops! { QUATERNION_POW, QUATERNION_INVERSE, QUATERNION_EVAL_CONJUGATE, }
