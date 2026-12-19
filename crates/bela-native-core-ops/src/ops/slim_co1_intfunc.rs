//! Integer validation and rational multiplicity, without a Python runtime.
use num_bigint::BigInt;
use num_traits::{One, Zero};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_ntheory::util;

pub static AS_INT: Op = Op::function(
    "_as_int",
    "sympy_bela._runtime._as_int",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Int(as_int(c, &a.value(0))?.into())),
).borrow_objects();
pub static MULTIPLICITY: Op = Op::function(
    "_multiplicity",
    "sympy_bela._runtime._multiplicity",
    &[pos("p", Ty::Any), pos("n", Ty::Any)],
    Ty::Int,
    |c, a| {
        let (p, n) = (a.value(0), a.value(1));
        let (Some(pf), Some(nf)) = (value_fraction(c, &p)?, value_fraction(c, &n)?) else {
            return Err(multiplicity_input(&c.host.to_str(&p)?, &c.host.to_str(&n)?).into());
        };
        Ok(Value::Int(multiplicity(&pf, &nf)?.into()))
    },
);

fn value_fraction(c: &Ctx<'_>, value: &Value) -> Result<Option<(BigInt, BigInt)>> {
    if let Value::Int(n) = value { return Ok(Some((n.to_big(), BigInt::one()))); }
    if let Some(e) = c.host.basic_expr(value)? { return Ok(fraction(&e)); }
    if !c.host.instance_of(value, &Value::Class("builtins.bool".into()))?
        && c.host.instance_of(value, &Value::Class("builtins.int".into()))?
    { return Ok(Some((c.host.index_integer(value)?.to_big(), BigInt::one()))); }
    Ok(None)
}

pub fn as_int(c: &Ctx<'_>, n: &Value) -> Result<BigInt> {
    if let Value::Int(i) = n {
        return Ok(i.to_big());
    }
    if let Value::Expr(e) = n
        && let Some(bela_core::Number::Integer(i)) = e.as_number()
    {
        return Ok(i.to_big());
    }
    if !c.host.instance_of(n, &Value::Class("builtins.bool".into()))?
        && (c.host.instance_of(n, &Value::Class("builtins.int".into()))?
            || c.host.instance_of(n, &Value::Class("sympy.core.numbers.Integer".into()))?
            || c.host.instance_of(n, &Value::Class("numbers.Integral".into()))?)
    {
        return Ok(c.host.index_integer(n)?.to_big());
    }
    Err(as_int_input(&c.host.repr(n)?).into())
}

pub fn as_int_input(repr: &str) -> Error {
    Error::InvalidArgument(format!("{repr} is not an integer"))
}

pub fn fraction(e: &Expr) -> Option<(BigInt, BigInt)> {
    e.as_number()?.as_fraction().map(|(p, q)| (p.to_big(), q.to_big()))
}

pub fn multiplicity_input(p: &str, n: &str) -> Error {
    Error::InvalidArgument(format!("expecting ints or fractions, got {p} and {n}"))
}

fn mult_int(p: &BigInt, n: &BigInt) -> bela_core::Result<i64> {
    if n.is_zero() {
        return Err(Error::InvalidArgument("no such integer exists".into()));
    }
    util::remove_count(n, p).map(|m| m as i64).map_err(Error::InvalidArgument)
}

pub fn multiplicity(
    (pp, pq): &(BigInt, BigInt),
    (np, nq): &(BigInt, BigInt),
) -> bela_core::Result<i64> {
    let one = BigInt::from(1);
    if pq == &one && nq == &one {
        return mult_int(pp, np);
    }
    if pq == &one {
        if np == &one {
            return Ok(-mult_int(pp, nq)?);
        }
        return Ok(mult_int(pp, np)? - mult_int(pp, nq)?);
    }
    if pp == &one {
        return mult_int(pq, nq);
    }
    let like = mult_int(pp, np)?.min(mult_int(pq, nq)?);
    let cross = mult_int(pq, np)?.min(mult_int(pp, nq)?);
    Ok(like - cross)
}

crate::register_ops! { AS_INT, MULTIPLICITY }
