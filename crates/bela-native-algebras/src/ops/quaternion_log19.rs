//! Quaternion logarithm wrapper; preserves the pre-existing #28565 subset.
use super::quaternion_wrappers11::{call, global, math_argument};
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::assume::{Fact, ask};

pub fn function(c: &Ctx<'_>, name: &str) -> Result<Value> {
    global(
        c,
        name,
        if name == "sqrt" {
            Value::Builtin("sqrt")
        } else {
            Value::Class(if name == "ln" {
                "log".into()
            } else {
                name.into()
            })
        },
    )
}
pub fn binary(c: &Ctx<'_>, op: Arith, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, op, &math_argument(c, a)?, &math_argument(c, b)?)
}
pub fn divide(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    c.host
        .div(c.core, &math_argument(c, a)?, &math_argument(c, b)?)
}
pub fn fact(c: &Ctx<'_>, v: Value, f: Fact) -> Result<bool> {
    Ok(ask(&c.sympify_expr(&v)?, f) == Some(true))
}
pub fn logarithm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let q = a.value(0);
    let sqrt = function(c, "sqrt")?;
    let square = |field| -> Result<Value> {
        raw_ops::square(c, &math_argument(c, attr::get(c, &q, field)?)?)
    };
    let sum = binary(c, Arith::Add, square("b")?, square("c")?)?;
    let sum = binary(c, Arith::Add, sum, square("d")?)?;
    let vn = call(c, &sqrt, vec![sum])?;
    let qn = attr::call(c, &q, "norm", vec![])?;
    // These are the existing core quaternion_log guards, not master's wider
    // vn==0 shortcut (which is deliberately NOT adopted for nilpotent parts).
    if fact(c, qn.clone(), Fact::Zero)? {
        return Err(bela_core::Error::InvalidArgument(
            "Cannot compute logarithm for a zero quaternion".into(),
        )
        .into());
    }
    let ln = function(c, "ln")?;
    let scalar = call(c, &ln, vec![qn.clone()])?;
    let mut positive_scalar = fact(c, attr::get(c, &q, "a")?, Fact::Positive)?;
    if positive_scalar {
        for field in ["b", "c", "d"] {
            if !fact(c, attr::get(c, &q, field)?, Fact::Zero)? {
                positive_scalar = false;
                break;
            }
        }
    }
    let mut parts = vec![scalar];
    if positive_scalar {
        parts.extend([Value::int(0), Value::int(0), Value::int(0)]);
    } else {
        for field in ["b", "c", "d"] {
            let part = attr::get(c, &q, field)?;
            let acos = function(c, "acos")?;
            let ratio = divide(c, attr::get(c, &q, "a")?, qn.clone())?;
            let angle = call(c, &acos, vec![ratio])?;
            let value = binary(c, Arith::Mul, part, angle)?;
            parts.push(divide(c, value, vn.clone())?);
        }
    }
    let cls = global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )?;
    call(c, &cls, parts)
}
pub static QUATERNION_LOG: Op = Op::method(
    "Quaternion.log",
    "sympy.algebras.quaternion.Quaternion.log",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    logarithm,
)
.borrow_objects();
crate::register_ops! {QUATERNION_LOG,}
