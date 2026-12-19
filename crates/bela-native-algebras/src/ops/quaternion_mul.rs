//! Quaternion multiplication through live conversion, fields and constructors.

use super::quaternion_wrappers11::{global, math_argument};
use crate::object::{attr, base, class, instance, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::assume::{Fact, ask};
use bela_core::{Error, Func};

pub static QUATERNION_MUL: Op = Op::method(
    "Quaternion.mul",
    "sympy.algebras.quaternion.Quaternion.mul",
    "Quaternion",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    mul,
)
.borrow_objects();

pub static QUATERNION_GENERIC_MUL: Op = Op::method(
    "Quaternion._generic_mul",
    "sympy.algebras.quaternion.Quaternion._generic_mul",
    "Quaternion",
    &[pos("q1", Ty::Any), pos("q2", Ty::Any)],
    Ty::Any,
    |c, a| generic(c, a.value(0), a.value(1)),
)
.staticmethod()
.borrow_objects();

pub fn mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let q = a.value(0);
    let function = attr::get(c, &q, "_generic_mul")?;
    let other = base::call_global(
        c,
        "sympy.algebras.quaternion",
        "_sympify",
        vec![a.value(1)],
        vec![],
        |c, values| {
            let op = &super::SYMPIFY;
            op.run(
                c,
                &crate::bind(op, values, vec![("strict", Value::Bool(true))])?,
            )
        },
    )?;
    base::construct(c, &function, vec![q, other], vec![])
}
pub fn constructor(c: &Ctx<'_>) -> Result<Value> {
    global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )
}
pub fn is_quaternion(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    c.host.instance_of(value, &constructor(c)?)
}
pub fn binary(c: &Ctx<'_>, op: Arith, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, op, &math_argument(c, a)?, &math_argument(c, b)?)
}
pub fn flag(c: &Ctx<'_>, value: &Value, name: &str, fact: Fact) -> Result<bool> {
    if !c.host.exports_containers()
        && let Value::Expr(expr) = value
    {
        return Ok(ask(expr, fact) == Some(true));
    }
    c.truthy(&attr::get(c, value, name)?)
}
pub fn part(c: &Ctx<'_>, value: &Value, name: &str, function: Func) -> Result<Value> {
    base::call_global(
        c,
        "sympy.algebras.quaternion",
        name,
        vec![value.clone()],
        vec![],
        |c, args| {
            Ok(Value::Expr(
                c.core.func(function, &[c.sympify_expr(&args[0])?])?,
            ))
        },
    )
}
pub fn multiply(c: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    if c.host.exports_containers() {
        if let Some(result) = c.host.binary_object("*", &left, &right)? {
            return Ok(result);
        }
    } else {
        for (value, name) in [(&left, "__mul__"), (&right, "__rmul__")] {
            if let Some(state) = instance::of(value)
                && class::find_method(instance::spec(&state)?, name).is_some()
            {
                if let Some(result) = slot::binary(c, "*", &left, &right)? {
                    return Ok(result);
                }
                break;
            }
        }
    }
    // The generic scalar branch receives sympified operands, as in Quaternion.mul.
    let basic_scalar = |value: Value| -> Result<Value> {
        if !c.host.exports_containers()
            && matches!(value, Value::Int(_) | Value::Float(_) | Value::Bool(_))
        {
            return Ok(Value::Expr(c.sympify_expr(&value)?));
        }
        Ok(value)
    };
    generic(c, basic_scalar(left)?, basic_scalar(right)?)
}
pub fn scalar(c: &Ctx<'_>, value: Value, q: Value, left: bool) -> Result<Value> {
    if c.truthy(&attr::get(c, &q, "real_field")?)? && flag(c, &value, "is_complex", Fact::Complex)?
    {
        let cls = constructor(c)?;
        let real = part(c, &value, "re", Func::Re)?;
        let imag = part(c, &value, "im", Func::Im)?;
        let complex = base::construct(
            c,
            &cls,
            vec![real, imag, Value::int(0), Value::int(0)],
            vec![],
        )?;
        return if left {
            multiply(c, complex, q)
        } else {
            multiply(c, q, complex)
        };
    }
    if flag(c, &value, "is_commutative", Fact::Commutative)? {
        let cls = constructor(c)?;
        let mut args = Vec::new();
        for field in ["a", "b", "c", "d"] {
            args.push(binary(
                c,
                Arith::Mul,
                value.clone(),
                attr::get(c, &q, field)?,
            )?);
        }
        return base::construct(c, &cls, args, vec![]);
    }
    Err(Error::InvalidArgument(
        "Only commutative expressions can be multiplied with a Quaternion.".into(),
    )
    .into())
}
pub fn product(
    c: &Ctx<'_>,
    a: &Value,
    af: &str,
    b: &Value,
    bf: &str,
    negate: bool,
) -> Result<Value> {
    let mut left = attr::get(c, a, af)?;
    if negate {
        left = raw_ops::negate(c, &math_argument(c, left)?)?;
    }
    binary(c, Arith::Mul, left, attr::get(c, b, bf)?)
}
pub fn generic(c: &Ctx<'_>, q1: Value, q2: Value) -> Result<Value> {
    if !is_quaternion(c, &q1)? && !is_quaternion(c, &q2)? {
        return binary(c, Arith::Mul, q1, q2);
    }
    if !is_quaternion(c, &q1)? {
        return scalar(c, q1, q2, true);
    }
    if !is_quaternion(c, &q2)? {
        return scalar(c, q2, q1, false);
    }
    let norm = if c
        .host
        .same_object(&attr::get(c, &q1, "_norm")?, &Value::None)
        && c.host
            .same_object(&attr::get(c, &q2, "_norm")?, &Value::None)
    {
        Value::None
    } else {
        binary(
            c,
            Arith::Mul,
            attr::call(c, &q1, "norm", vec![])?,
            attr::call(c, &q2, "norm", vec![])?,
        )?
    };
    let cls = constructor(c)?;
    let p = |af, bf, neg| product(c, &q1, af, &q2, bf, neg);
    let a = binary(c, Arith::Sub, p("b", "b", true)?, p("c", "c", false)?)?;
    let a = binary(c, Arith::Sub, a, p("d", "d", false)?)?;
    let a = binary(c, Arith::Add, a, p("a", "a", false)?)?;
    let b = binary(c, Arith::Add, p("b", "a", false)?, p("c", "d", false)?)?;
    let b = binary(c, Arith::Sub, b, p("d", "c", false)?)?;
    let b = binary(c, Arith::Add, b, p("a", "b", false)?)?;
    let component_c = binary(c, Arith::Add, p("b", "d", true)?, p("c", "a", false)?)?;
    let component_c = binary(c, Arith::Add, component_c, p("d", "b", false)?)?;
    let component_c = binary(c, Arith::Add, component_c, p("a", "c", false)?)?;
    let d = binary(c, Arith::Sub, p("b", "c", false)?, p("c", "b", false)?)?;
    let d = binary(c, Arith::Add, d, p("d", "a", false)?)?;
    let d = binary(c, Arith::Add, d, p("a", "d", false)?)?;
    base::construct(
        c,
        &cls,
        vec![a, b, component_c, d],
        vec![("norm".into(), norm)],
    )
}

crate::register_ops! { QUATERNION_MUL, QUATERNION_GENERIC_MUL, }
