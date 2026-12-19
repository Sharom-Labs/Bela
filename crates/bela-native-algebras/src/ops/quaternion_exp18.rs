//! Quaternion exponential's already-adopted master #30141 source body.
//! The math kernels and sinc/scalar-limit target are unchanged by this port.
use super::quaternion_wrappers11::{call, global, math_argument};
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};

pub fn binary(c: &Ctx<'_>, op: Arith, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, op, &math_argument(c, a)?, &math_argument(c, b)?)
}
pub fn function(c: &Ctx<'_>, name: &str) -> Result<Value> {
    global(
        c,
        name,
        if name == "sqrt" {
            Value::Builtin("sqrt")
        } else {
            Value::Class(name.into())
        },
    )
}
pub fn exp_a(c: &Ctx<'_>, q: &Value) -> Result<Value> {
    let f = function(c, "exp")?;
    call(c, &f, vec![attr::get(c, q, "a")?])
}
pub fn cos_norm(c: &Ctx<'_>, norm: &Value) -> Result<Value> {
    call(c, &function(c, "cos")?, vec![norm.clone()])
}
pub fn constructor(c: &Ctx<'_>) -> Result<Value> {
    global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )
}
pub fn construct(c: &Ctx<'_>, cls: Value, args: Vec<Value>, q: &Value) -> Result<Value> {
    let real_field = attr::get(c, q, "real_field")?;
    let args = args
        .into_iter()
        .map(|x| math_argument(c, x))
        .collect::<Result<Vec<_>>>()?;
    base::construct(c, &cls, args, vec![("real_field".into(), real_field)])
}
pub fn exponential(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let q = a.value(0);
    let sqrt = function(c, "sqrt")?;
    let square = |field| -> Result<Value> {
        raw_ops::square(c, &math_argument(c, attr::get(c, &q, field)?)?)
    };
    let sum = binary(c, Arith::Add, square("b")?, square("c")?)?;
    let sum = binary(c, Arith::Add, sum, square("d")?)?;
    let norm = call(c, &sqrt, vec![sum])?;
    let scalar = binary(c, Arith::Mul, exp_a(c, &q)?, cos_norm(c, &norm)?)?;
    if c.truthy(&attr::get(c, &norm, "is_zero")?)? {
        let cls = constructor(c)?;
        let mut args = vec![scalar.clone()];
        for field in ["b", "c", "d"] {
            args.push(binary(
                c,
                Arith::Mul,
                scalar.clone(),
                attr::get(c, &q, field)?,
            )?);
        }
        return construct(c, cls, args, &q);
    }
    let a = exp_a(c, &q)?;
    let sinc = call(c, &function(c, "sinc")?, vec![norm.clone()])?;
    let scale = binary(c, Arith::Mul, a.clone(), sinc)?;
    let cls = constructor(c)?;
    let mut args = vec![binary(c, Arith::Mul, a, cos_norm(c, &norm)?)?];
    for field in ["b", "c", "d"] {
        args.push(binary(
            c,
            Arith::Mul,
            scale.clone(),
            attr::get(c, &q, field)?,
        )?);
    }
    construct(c, cls, args, &q)
}

pub static QUATERNION_EXP: Op = Op::method(
    "Quaternion.exp",
    "sympy.algebras.quaternion.Quaternion.exp",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    exponential,
)
.borrow_objects();
crate::register_ops! { QUATERNION_EXP, }
