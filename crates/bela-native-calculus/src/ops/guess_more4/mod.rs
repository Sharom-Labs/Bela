//! Continued fractions over engine floor and caller numeric operators.
use crate::ops::n12_calls::{Arith, binary as runtime_binary};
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
use crate::{
    Value,
    op::{Lit, Op, Ty, opt, pos},
};
pub static RATIONALIZE: Op = Op::function(
    "rationalize",
    "sympy.concrete.guess.rationalize",
    &[pos("x", Ty::Any), opt("maxcoeff", Ty::Any, Lit::Int(10000))],
    Ty::Any,
    |c, a| {
        let mut x = a.value(0);
        let maxcoeff = a.value(1);
        let (mut p0, mut p1, mut q0, mut q1) =
            (Value::int(0), Value::int(1), Value::int(1), Value::int(0));
        let floor = |x: &Value| -> crate::Result<Value> {
            Ok(Value::Expr(
                c.core
                    .func(bela_core::Func::Floor, &[c.sympify_expr(x)?])?,
            ))
        };
        let mut coefficient = floor(&x)?;
        while c.host.compare("<", &coefficient, &maxcoeff)? || c.host.eq(&q1, &Value::int(0))? {
            let p = binary(
                c,
                Arith::Add,
                &binary(c, Arith::Mul, &coefficient, &p1)?,
                &p0,
            )?;
            let q = binary(
                c,
                Arith::Add,
                &binary(c, Arith::Mul, &coefficient, &q1)?,
                &q0,
            )?;
            (p0, p1) = (p1, p);
            (q0, q1) = (q1, q);
            if c.host.eq(&x, &coefficient)? {
                break;
            }
            x = divide(c, &Value::int(1), &binary(c, Arith::Sub, &x, &coefficient)?)?;
            coefficient = floor(&x)?;
        }
        let numerator = Value::Expr(c.sympify_expr(&p1)?);
        divide(c, &numerator, &q1)
    },
);
