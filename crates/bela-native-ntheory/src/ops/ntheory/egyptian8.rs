//! Shared-table operations of `sympy.ntheory.egyptian_fraction` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use num_bigint::BigInt;
use bela_core::{Error, Integer};
use bela_ntheory::egyptian as eg;

use super::misc::rational_of;
use super::{as_int, int_val};

/// Whether an argument is a SymPy `Integer` rather than a Python `int`:
/// SymPy's arithmetic on it keeps the type in the results.
fn is_sympy(v: &Value) -> bool {
    matches!(v, Value::Expr(_))
}

/// The denominators as Python `int`s, or `Integer`s where `sympy` says so.
fn typed(c: &Ctx<'_>, v: Vec<BigInt>, sympy: impl Fn(usize) -> bool) -> Value {
    Value::List(
        v.into_iter()
            .enumerate()
            .map(|(i, n)| {
                if sympy(i) {
                    Value::Expr(c.core.integer(Integer::from_big(n)))
                } else {
                    int_val(n)
                }
            })
            .collect(),
    )
}

/// `egypt_greedy(x, y)`
pub static EGYPT_GREEDY: Op = Op::function(
    "egypt_greedy",
    "sympy.ntheory.egyptian_fraction.egypt_greedy",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    egypt_greedy,
);

fn egypt_greedy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (as_int(c, &a.value(0))?, as_int(c, &a.value(1))?);
    // `[y]` for x == 1; otherwise every term mixes x and y.
    if x == BigInt::from(0) {
        // `(-y) % x` (was a panic).
        return Err(Error::ZeroDivision("integer modulo by zero".into()).into());
    }
    let (sx, sy) = (is_sympy(&a.value(0)), is_sympy(&a.value(1)));
    let sympy = if x == BigInt::from(1) { sy } else { sx || sy };
    let terms = eg::greedy_checked(&x, &y).map_err(|e| match e {
        eg::GreedyError::ZeroDivision => Error::ZeroDivision("integer modulo by zero".into()),
        eg::GreedyError::Recursion => Error::Recursion(
            if c.host.cpython_minor() == 11 {
                "maximum recursion depth exceeded in comparison"
            } else {
                "maximum recursion depth exceeded"
            }
            .into(),
        ),
    })?;
    Ok(typed(c, terms, |_| sympy))
}

/// `egypt_graham_jewett(x, y)`
pub static EGYPT_GRAHAM_JEWETT: Op = Op::function(
    "egypt_graham_jewett",
    "sympy.ntheory.egyptian_fraction.egypt_graham_jewett",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    egypt_graham_jewett,
);

fn egypt_graham_jewett(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (as_int(c, &a.value(0))?, as_int(c, &a.value(1))?);
    // Every term derives from `[y] * x`.
    let sympy = is_sympy(&a.value(1));
    let r = eg::graham_jewett(&x, &y).map_err(|_| Error::Memory)?;
    Ok(typed(c, r, |_| sympy))
}

/// `egypt_takenouchi(x, y)`
pub static EGYPT_TAKENOUCHI: Op = Op::function(
    "egypt_takenouchi",
    "sympy.ntheory.egyptian_fraction.egypt_takenouchi",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    egypt_takenouchi,
);

fn egypt_takenouchi(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (as_int(c, &a.value(0))?, as_int(c, &a.value(1))?);
    // Every term derives from y.
    let sympy = is_sympy(&a.value(1));
    let r = eg::takenouchi(&x, &y).map_err(|_| Error::Memory)?;
    Ok(typed(c, r, |_| sympy))
}

/// `egypt_golomb(x, y)`
pub static EGYPT_GOLOMB: Op = Op::function(
    "egypt_golomb",
    "sympy.ntheory.egyptian_fraction.egypt_golomb",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    egypt_golomb,
);

fn egypt_golomb(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (as_int(c, &a.value(0))?, as_int(c, &a.value(1))?);
    let err = |e| match e {
        eg::InvertError::ZeroDivision => Error::ZeroDivision("integer modulo by zero".into()),
        eg::InvertError::NotInvertible => Error::Polynomial("NotInvertible: zero divisor".into()),
    };
    let r = eg::try_golomb(&x, &y).map_err(err)?;
    // Only the top-level term (`y`, or `xp*y`) has y's type: `xp` is the
    // `int` of `ZZ.invert(int(x), int(y))` and the recursion runs on it.
    // `sorted` is stable, so that term is the first one of its value.
    let top = if x == BigInt::from(1) {
        y.clone()
    } else {
        eg::zz_invert(&x, &y).map_err(err)? * &y
    };
    let sy = is_sympy(&a.value(1));
    let at = r.iter().position(|n| *n == top);
    Ok(typed(c, r, |i| sy && Some(i) == at))
}

/// `egypt_harmonic(r)`
pub static EGYPT_HARMONIC: Op = Op::function(
    "egypt_harmonic",
    "sympy.ntheory.egyptian_fraction.egypt_harmonic",
    &[pos("r", Ty::Any)],
    Ty::Any,
    egypt_harmonic,
);

fn egypt_harmonic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some((x, y)) = rational_of(&a.value(0)) else {
        return Err(Error::Type("egypt_harmonic expects a Rational".into()).into());
    };
    let (prefix, (rp, rq)) = eg::harmonic(&x, &y);
    let int = |n: BigInt| c.core.integer(Integer::from_big(n));
    let rest = c.core.div(&int(rp), &int(rq))?;
    let prefix = prefix.into_iter().map(|d| Value::Expr(int(d))).collect();
    Ok(Value::Tuple(vec![Value::List(prefix), Value::Expr(rest)]))
}

crate::register_ops! {
    EGYPT_GREEDY,
    EGYPT_GRAHAM_JEWETT,
    EGYPT_TAKENOUCHI,
    EGYPT_GOLOMB,
    EGYPT_HARMONIC,
}
