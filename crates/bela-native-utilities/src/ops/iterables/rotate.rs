//! The rotations of `sympy.utilities.iterables`: `rotate_left`,
//! `rotate_right`, `least_rotation`, `minlex` and `rotations`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::ToPrimitive as _;
use bela_combinatorics::iterables::sequences;

use super::{Seq, boxed, generator};
use crate::context::Ctx;
use crate::context::readers::{exact_int, integer, list, type_error};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `items[y:] + items[:y]` for `y` reduced modulo the length.
fn rotated(items: &[Value], y: i64) -> Vec<Value> {
    let n = items.len();
    if n == 0 {
        return vec![];
    }
    let y = y.rem_euclid(n as i64) as usize;
    let mut out = items[y..].to_vec();
    out.extend_from_slice(&items[..y]);
    out
}

/// Python's `y % n`, followed by slice-bound normalization. Evaluate the
/// remainder before asking for an index: `None` fails at `%`, floats at slicing,
/// and user-defined `__mod__` results need not already lie in `[0, n)`.
fn offset(ctx: &Ctx<'_>, y: &Value, n: usize, right: bool) -> Result<i64> {
    let n = BigInt::from(n);
    let remainder = if let Some(y) = exact_int(y) {
        y.mod_floor(&n)
    } else {
        // These native kinds have no remainder protocol. Do not coerce them
        // to integers (or symbolic expressions) before applying the operator.
        if matches!(
            y,
            Value::None
                | Value::List(_)
                | Value::Tuple(_)
                | Value::Dict(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
        ) {
            return Err(type_error(format!(
                "unsupported operand type(s) for %: '{}' and 'int'",
                ctx.host.type_name(y)
            )));
        }
        let r = ctx.host.rem(ctx.core, y, &Value::Int(n.clone().into()))?;
        if exact_int(&r).is_none() && !ctx.host.has_attr(&r, "__index__") {
            return Err(type_error(
                "slice indices must be integers or None or have an __index__ method",
            ));
        }
        integer(ctx, &r)?
    };
    let index = if right { &n - remainder } else { remainder };
    let index = if index < BigInt::from(0) {
        index + &n
    } else {
        index
    };
    Ok(index
        .max(BigInt::from(0))
        .min(n)
        .to_i64()
        .expect("sequence length fits i64"))
}

/// SymPy's `rotate_left(x, y)` (`right`: `rotate_right`).
fn rotate(ctx: &Ctx<'_>, x: &Value, y: &Value, right: bool) -> Result<Value> {
    let seq = Seq::read(ctx, x)?;
    if seq.items.is_empty() {
        return Ok(Value::List(vec![]));
    }
    let y = offset(ctx, y, seq.items.len(), right)?;
    seq.of(ctx, rotated(&seq.items, y))
}

pub static ROTATE_LEFT: Op = Op::function(
    "rotate_left",
    "sympy.utilities.iterables.rotate_left",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    |ctx, a| rotate(ctx, &a.value(0), &a.value(1), false),
);

pub static ROTATE_RIGHT: Op = Op::function(
    "rotate_right",
    "sympy.utilities.iterables.rotate_right",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    |ctx, a| rotate(ctx, &a.value(0), &a.value(1), true),
);

/// SymPy's `least_rotation(x, key)` of the items.
fn least(ctx: &Ctx<'_>, items: &[Value], key: &Value) -> Result<usize> {
    let keys: Vec<Value> = if key.is_none() {
        items.to_vec()
    } else {
        items
            .iter()
            .map(|x| ctx.call_value(key, vec![x.clone()]))
            .collect::<Result<_>>()?
    };
    sequences::least_rotation(
        items.len(),
        |i, j| ctx.host.eq(&items[i], &items[j]),
        |i, j| ctx.host.compare("<", &keys[i], &keys[j]),
    )
}

pub static LEAST_ROTATION: Op = Op::function(
    "least_rotation",
    "sympy.utilities.iterables.least_rotation",
    &[pos("x", Ty::Any), opt("key", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let items = list(ctx, &a.value(0))?;
        Ok(Value::int(least(ctx, &items, &a.value(1))? as i64))
    },
);

/// Python's `a < b` of two sequences of one type and length.
fn sequence_lt(ctx: &Ctx<'_>, a: &[Value], b: &[Value]) -> Result<bool> {
    for (x, y) in a.iter().zip(b) {
        if !ctx.host.eq(x, y)? {
            return ctx.host.compare("<", x, y);
        }
    }
    Ok(a.len() < b.len())
}

pub static MINLEX: Op = Op::function(
    "minlex",
    "sympy.utilities.iterables.minlex",
    &[
        pos("seq", Ty::Any),
        opt("directed", Ty::Any, Lit::Bool(true)),
        opt("key", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let key = a.value(2);
        let seq = Seq::read(ctx, &a.value(0))?;
        let mut best = rotated(&seq.items, least(ctx, &seq.items, &key)? as i64);
        if !a.truthy(ctx, 1)? {
            let rseq: Vec<Value> = seq.items.iter().rev().cloned().collect();
            let rbest = rotated(&rseq, least(ctx, &rseq, &key)? as i64);
            // `min(best, rbest, key=key)`.
            let less = if key.is_none() {
                sequence_lt(ctx, &rbest, &best)?
            } else {
                let kr = ctx.call_value(&key, vec![seq.of(ctx, rbest.clone())?])?;
                let kb = ctx.call_value(&key, vec![seq.of(ctx, best.clone())?])?;
                ctx.host.compare("<", &kr, &kb)?
            };
            if less {
                best = rbest;
            }
        }
        if seq.is_text() {
            seq.of(ctx, best)
        } else {
            Ok(Value::Tuple(best))
        }
    },
);

pub static ROTATIONS: Op = Op::function(
    "rotations",
    "sympy.utilities.iterables.rotations",
    &[pos("s", Ty::Any), opt("dir", Ty::Any, Lit::Int(1))],
    Ty::Any,
    |_, a| {
        let (s, dir) = (a.value(0), a.value(1));
        Ok(generator(move |ctx| {
            let mut seq = list(ctx, &s)?;
            let mut left = seq.len();
            let mut resumed = false;
            Ok(boxed(move |ctx| {
                // `seq = rotate_left(seq, dir)` after each `yield`, the
                // last included.
                if resumed {
                    seq = rotated(&seq, offset(ctx, &dir, seq.len(), false)?);
                }
                if left == 0 {
                    return Ok(None);
                }
                left -= 1;
                resumed = true;
                Ok(Some(Value::List(seq.clone())))
            }))
        }))
    },
);
