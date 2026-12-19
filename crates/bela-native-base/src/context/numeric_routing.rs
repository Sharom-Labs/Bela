//! Existing neutral caller-numeric routing shared with concrete receivers.
use crate::Arith;
use crate::Value;
use crate::raw_ops::scalar_binary as runtime_binary;
use crate::{Host, context::Ctx};
fn native_number(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Float(_) | Value::Bool(_))
        || matches!(v,Value::Expr(e) if e.as_number().is_some())
}
pub fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> crate::Result<Value> {
    if native_number(a) && native_number(b) {
        runtime_binary(&Ctx::new(c.core, &crate::NativeHost), op, a, b)
    } else {
        runtime_binary(c, op, a, b)
    }
}
pub fn divide(c: &Ctx<'_>, a: &Value, b: &Value) -> crate::Result<Value> {
    if native_number(a) && native_number(b) {
        crate::NativeHost.div(c.core, a, b)
    } else {
        c.host.div(c.core, a, b)
    }
}

use crate::Result;
use num_traits::{Signed, ToPrimitive, Zero};
use bela_core::Error;

pub fn quotient(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    let primitive = |v: &Value| matches!(v, Value::Int(_) | Value::Bool(_) | Value::Float(_));
    if primitive(a) && primitive(b) {
        if !matches!(a, Value::Float(_)) && !matches!(b, Value::Float(_)) {
            let (p, q) = (c.host.int(a)?.to_big(), c.host.int(b)?.to_big());
            if q.is_zero() {
                return Err(Error::ZeroDivision("division by zero".into()).into());
            }
            let negative_zero = p.is_zero() && q.is_negative();
            let f = num_rational::BigRational::new(p, q)
                .to_f64()
                .filter(|f| f.is_finite())
                .ok_or_else(|| {
                    Error::Overflow("integer division result too large for a float".into())
                })?;
            return Ok(Value::Float(if negative_zero { -0.0 } else { f }));
        }
        let (x, y) = (c.host.float(a)?, c.host.float(b)?);
        if y == 0.0 {
            return Err(Error::ZeroDivision("float division by zero".into()).into());
        }
        return Ok(Value::Float(x / y));
    }
    divide(c, a, b)
}
