//! `sympy.combinatorics.prufer.Prufer`: moving through the Prufer
//! sequences of the labelled trees on `n` nodes by rank.

use num_bigint::BigInt;
use num_traits::ToPrimitive;
use bela_combinatorics::prufer as pr;

use super::classes::{base_class, class_named};
use super::support::*;
use crate::context::Ctx;
use crate::error::Result;
use crate::integer_input::as_int;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `Prufer(sequence of the given rank on n nodes)` of the class `cls`.
fn unrank(ctx: &Ctx<'_>, cls: &Value, rank: &BigInt, n: &BigInt) -> Result<Value> {
    let Some(n) = n.to_i64() else {
        return Err(value_error("too many nodes"));
    };
    let seq = pr::unrank(rank, n);
    super::objects::call_class(
        ctx,
        cls,
        vec![Value::List(seq.into_iter().map(Value::int).collect())],
    )
}

pub static PRUFER_UNRANK: Op = Op::method(
    "Prufer.unrank",
    "sympy.combinatorics.prufer.Prufer.unrank",
    "Prufer",
    &[
        pos("self", Ty::Any),
        pos("rank", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(2))?;
        let rank = as_int(ctx, &a.value(1))?;
        unrank(ctx, &base_class(ctx, &a.value(0), "Prufer"), &rank, &n)
    },
)
.classmethod();

/// `Prufer.next`/`Prufer.prev`: the tree `sign * delta` ranks further.
fn step(ctx: &Ctx<'_>, this: &Value, delta: &Value, sign: i32) -> Result<Value> {
    let rank = py_int(ctx, &ctx.host.get_attr(this, "rank")?)?;
    let nodes = py_int(ctx, &ctx.host.get_attr(this, "nodes")?)?;
    let rank = rank + as_int(ctx, delta)? * sign;
    unrank(ctx, &class_named(ctx, this, "Prufer")?, &rank, &nodes)
}

pub static PRUFER_NEXT: Op = Op::method(
    "Prufer.next",
    "sympy.combinatorics.prufer.Prufer.next",
    "Prufer",
    &[pos("self", Ty::Any), opt("delta", Ty::Any, Lit::Int(1))],
    Ty::Any,
    |ctx, a| step(ctx, &a.value(0), &a.value(1), 1),
);

pub static PRUFER_PREV: Op = Op::method(
    "Prufer.prev",
    "sympy.combinatorics.prufer.Prufer.prev",
    "Prufer",
    &[pos("self", Ty::Any), opt("delta", Ty::Any, Lit::Int(1))],
    Ty::Any,
    |ctx, a| step(ctx, &a.value(0), &a.value(1), -1),
);
