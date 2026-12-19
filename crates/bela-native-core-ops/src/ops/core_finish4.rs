//! Final core class helpers and exact numeric comparisons.
use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::Result,
    op::{Lit, Op, Ty, opt, pos},
};
use bela_core::Number;
use bela_core::bela_mp::mpf as mp;
pub fn equal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (
        c.strict_sympify(&a.value(0))?,
        c.strict_sympify(&a.value(1))?,
    );
    let float = |e: &bela_core::Expr| match e.as_number() {
        Some(Number::Float(f)) => Some(f.mpf().clone()),
        _ => None,
    };
    let same = match (float(&x), float(&y)) {
        (None, None) => c
            .host
            .eq(&Value::Expr(x.clone()), &Value::Expr(y.clone()))?,
        (Some(f), Some(g)) => mp::mpf_eq(&f, &g),
        (Some(f), None) | (None, Some(f)) => {
            let r = if matches!(x.as_number(), Some(Number::Float(_))) {
                &y
            } else {
                &x
            };
            r.as_number()
                .and_then(Number::as_fraction)
                .is_some_and(|(p, q)| {
                    let q = q.to_big();
                    if q.trailing_zeros() != Some(q.bits().saturating_sub(1)) {
                        return false;
                    }
                    let expected =
                        mp::from_man_exp(p.to_big(), 1 - q.bits() as i64, 0, mp::ROUND_FAST);
                    mp::mpf_eq(&expected, &f)
                })
        }
    };
    Ok(Value::Bool(same))
}
pub fn close(c: &Ctx<'_>, x: &Value, y: &Value, rtol: f64, atol: f64) -> Result<bool> {
    let seq = matches!(x, Value::List(_) | Value::Tuple(_))
        || matches!(x, Value::Foreign(_))
            && (c
                .host
                .instance_of(x, &Value::Class("builtins.list".into()))?
                || c.host
                    .instance_of(x, &Value::Class("builtins.tuple".into()))?);
    if seq
        && c.host
            .same_object(&c.host.class_of(x)?, &c.host.class_of(y)?)
    {
        if c.host.sequence_len(x)? != c.host.sequence_len(y)? {
            return Ok(false);
        }
        let (ix, iy) = (c.host.iterator(x)?, c.host.iterator(y)?);
        while let Some(a) = c.host.next_object(&ix)? {
            let Some(b) = c.host.next_object(&iy)? else {
                break;
            };
            if !close(c, &a, &b, rtol, atol)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    Ok(c.core
        .all_close(&c.strict_sympify(x)?, &c.strict_sympify(y)?, rtol, atol))
}
pub static EQUAL: Op = Op::function(
    "equal_valued",
    "sympy.core.numbers.equal_valued",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    equal,
);
pub static CLOSE: Op = Op::function(
    "all_close",
    "sympy.core.numbers.all_close",
    &[
        pos("expr1", Ty::Any),
        pos("expr2", Ty::Any),
        opt("rtol", Ty::Any, Lit::Float(1e-5)),
        opt("atol", Ty::Any, Lit::Float(1e-8)),
    ],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(close(
            c,
            &a.value(0),
            &a.value(1),
            c.host.float(&a.value(2))?,
            c.host.float(&a.value(3))?,
        )?))
    },
)
.borrow_objects();
