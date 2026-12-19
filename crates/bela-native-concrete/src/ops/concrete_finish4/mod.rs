//! Recurrence detection and rational generating functions.
use super::polys::elements::operators::Arith;
pub use crate::context::numeric_routing::quotient;
use crate::context::numeric_routing::{binary, divide};
use crate::{
    Value,
    bind::{Args, bind},
    context::Ctx,
    error::Result,
    op::{Lit, Op, Ty, opt, pos},
};
use bela_core::Error;

fn call(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    op.run(c, &bind::<String>(op, args, vec![])?)
}
fn neg(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if matches!(v, Value::Foreign(_)) {
        return c.host.call_method_preserving(v, "__neg__", vec![], vec![]);
    }
    binary(c, Arith::Mul, &Value::int(-1), v)
}
fn at(c: &Ctx<'_>, v: &Value, i: usize) -> Result<Value> {
    if let Some(list) = crate::object::list::of(v) {
        return crate::object::list::get_item(&list, i as i64);
    }
    if matches!(v, Value::List(_) | Value::Tuple(_)) && i >= c.host.sequence_len(v)? {
        return Err(Error::Index(format!(
            "{} index out of range",
            if matches!(v, Value::List(_)) {
                "list"
            } else {
                "tuple"
            }
        ))
        .into());
    }
    c.host.sequence_item(v, i)
}
static DENOM: crate::operation_ref::OperationRef = crate::operation_ref::OperationRef::new("denom");
fn recurrence(c: &Ctx<'_>, mut l: Value) -> Result<Vec<Value>> {
    let mut q1 = vec![Value::int(0)];
    let mut q2 = vec![Value::int(1)];
    let (mut b, z) = (0, c.host.sequence_len(&l)? >> 1);
    while q2.len() <= z {
        while c.host.eq(&at(c, &l, b)?, &Value::int(0))? {
            b += 1;
            if b == c.host.sequence_len(&l)? {
                let mut scale = Value::int(1);
                for q in &q2 {
                    let den = call(c, &DENOM, vec![q.clone()])?;
                    scale = call(c, &super::polys::LCM, vec![scale, den])?;
                }
                if c.host
                    .compare("<", &binary(c, Arith::Mul, &q2[0], &scale)?, &Value::int(0))?
                {
                    scale = neg(c, &scale)?;
                }
                return q2
                    .iter()
                    .map(|q| {
                        Ok(Value::Int(c.host.int(&binary(
                            c,
                            Arith::Mul,
                            q,
                            &scale,
                        )?)?))
                    })
                    .collect();
            }
        }
        let a = divide(c, &Value::Expr(c.core.one()), &at(c, &l, b)?)?;
        let mut m = vec![a.clone()];
        for k in b + 1..c.host.sequence_len(&l)? {
            let mut sum = Value::int(0);
            for j in b..k {
                let index = (b as isize - j as isize - 1 + m.len() as isize) as usize;
                let product = binary(c, Arith::Mul, &at(c, &l, j + 1)?, &m[index])?;
                sum = binary(c, Arith::Add, &sum, &product)?;
            }
            m.push(binary(c, Arith::Mul, &neg(c, &sum)?, &a)?);
        }
        l = Value::List(m);
        let mut m = vec![Value::int(0); q2.len().max(b + q1.len())];
        for (k, q) in q2.iter().enumerate() {
            m[k] = binary(c, Arith::Mul, &a, q)?;
        }
        for (k, q) in q1.iter().enumerate() {
            m[k + b] = binary(c, Arith::Add, &m[k + b], q)?;
        }
        loop {
            let last = m
                .last()
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            if !c.host.eq(last, &Value::int(0))? {
                break;
            }
            m.pop();
        }
        q1 = std::mem::replace(&mut q2, m);
        b = 1;
    }
    Ok(vec![Value::int(0)])
}
pub static VECTOR: Op = Op::function(
    "find_simple_recurrence_vector",
    "sympy.concrete.guess.find_simple_recurrence_vector",
    &[pos("l", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::List(recurrence(c, a.value(0))?)),
)
.borrow_objects();
fn power(c: &Ctx<'_>, x: &Value, k: usize) -> Result<Value> {
    Ok(match x {
        Value::Int(n) => Value::Int(n.pow(k as u32)),
        Value::Bool(b) => Value::int(i64::from(*b || k == 0)),
        Value::Float(f) => Value::Float(f.powf(k as f64)),
        Value::Foreign(_) => {
            return c
                .host
                .call_method_preserving(x, "__pow__", vec![Value::int(k as i64)], vec![]);
        }
        _ => Value::Expr(c.core.pow(&c.sympify_expr(x)?, &c.core.integer(k as i64))?),
    })
}
fn rational(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    let q = recurrence(c, input.clone())?;
    if q.len() <= 1 {
        return Ok(Value::None);
    }
    let x = match a.value(1) {
        Value::Builtin("x") => Value::Expr(c.core.symbol("x")),
        v => v,
    };
    let mut p = vec![];
    for i in 0..c.host.sequence_len(&input)? >> 1 {
        let mut sum = Value::int(0);
        for (k, coefficient) in q.iter().enumerate().take(i + 1) {
            sum = binary(
                c,
                Arith::Add,
                &sum,
                &binary(c, Arith::Mul, &at(c, &input, i - k)?, coefficient)?,
            )?;
        }
        p.push(sum);
    }
    let polynomial = |coeffs: &[Value]| -> Result<Value> {
        let mut sum = Value::int(0);
        for (k, coefficient) in coeffs.iter().enumerate() {
            sum = binary(
                c,
                Arith::Add,
                &sum,
                &binary(c, Arith::Mul, coefficient, &power(c, &x, k)?)?,
            )?;
        }
        Ok(sum)
    };
    quotient(c, &polynomial(&p)?, &polynomial(&q)?)
}
pub static RATIONAL: Op = Op::function(
    "guess_generating_function_rational",
    "sympy.concrete.guess.guess_generating_function_rational",
    &[pos("v", Ty::Any), opt("X", Ty::Any, Lit::Name("x"))],
    Ty::Any,
    rational,
)
.borrow_objects();

pub static RECURRENCE: Op = Op::function(
    "find_simple_recurrence",
    "sympy.concrete.guess.find_simple_recurrence",
    &[
        pos("v", Ty::Any),
        opt("A", Ty::Any, Lit::Name("a")),
        opt("N", Ty::Any, Lit::Name("n")),
    ],
    Ty::Any,
    |c, a| {
        let q = recurrence(c, a.value(0))?;
        if q.len() <= 1 {
            return Ok(Value::Expr(c.core.zero()));
        }
        let function = match a.value(1) {
            Value::Builtin("a") => Value::Function(bela_core::raw::FunctionRef::Head(
                bela_core::function::FunctionHead::undefined("a", &[])?,
            )),
            v => v,
        };
        let n = match a.value(2) {
            Value::Builtin("n") => Value::Expr(c.core.symbol("n")),
            v => v,
        };
        let mut terms = vec![];
        for (k, coefficient) in q.iter().enumerate() {
            let index = binary(
                c,
                Arith::Sub,
                &binary(
                    c,
                    Arith::Sub,
                    &binary(c, Arith::Add, &n, &Value::int(q.len() as i64))?,
                    &Value::int(1),
                )?,
                &Value::int(k as i64),
            )?;
            let value = c.call_value(&function, vec![index])?;
            terms.push(c.sympify_expr(&binary(c, Arith::Mul, coefficient, &value)?)?);
        }
        Ok(Value::Expr(c.core.add(terms)?))
    },
)
.borrow_objects();
