//! Native prime operations, separate from the SymPy generation API.

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use bela_core::{Error, Integer};
use bela_ntheory::{generate as ng, primetest};
use bela_sets::primes;

use super::{as_int, index, int_val, value_error};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static IS_PRIME: Op = Op::function(
    "is_prime",
    "sympy_bela.ext.native.is_prime",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| Ok(Value::Bool(primetest::isprime(&as_int(ctx, &a.value(0))?))),
);

pub static PRIME_COUNT: Op = Op::function(
    "prime_count",
    "sympy_bela.ext.native.prime_count",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        ctx.detached_value(|| ng::primepi(&n))?
            .map(int_val)
            .map_err(overflow)
    },
);

pub static NTH_PRIME: Op = Op::function(
    "nth_prime",
    "sympy_bela.ext.native.nth_prime",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        if !n.is_positive() {
            return Err(value_error("n must be a positive prime index"));
        }
        let n = n
            .to_u64()
            .ok_or_else(|| overflow("prime index exceeds the counting budget".into()))?;
        ctx.detached_value(|| ng::prime(n))?.map(int_val).map_err(overflow)
    },
);

pub static PRIMES: Op = Op::function(
    "primes",
    "sympy_bela.ext.native.primes",
    &[pos("a", Ty::Any), opt("b", Ty::Any, Lit::None)],
    Ty::Basic,
    |ctx, a| {
        let first = as_int(ctx, &a.value(0))?;
        let second = a.value(1);
        let (lo, hi) = if second.is_none() {
            (BigInt::from(2), first)
        } else {
            (first, as_int(ctx, &second)?)
        };
        Ok(Value::Expr(primes::bounded(
            ctx.core,
            Integer::from_big(lo),
            Integer::from_big(hi),
        )))
    },
);

pub static PRIMES_SET: Op = Op::function(
    "primes_set",
    "sympy_bela.ext.native.primes_set",
    &[],
    Ty::Basic,
    |ctx, _| Ok(Value::Expr(primes::all(ctx.core))),
);

fn overflow(message: String) -> NativeError {
    Error::Overflow(message).into()
}

fn sequence(ctx: &Ctx<'_>, args: &Args) -> Result<ng::PrimeSequence> {
    let expr = args.expr(ctx, 0)?;
    let (lo, hi) =
        primes::bounds(&expr).ok_or_else(|| Error::Type("expected a prime sequence".into()))?;
    Ok(ng::PrimeSequence::new(lo.to_big(), hi.to_big()))
}

pub static PRIME_SEQUENCE_LEN: Op = Op::method(
    "PrimeSequence.__len__",
    "sympy_bela.ext.native.PrimeSequence.__len__",
    "PrimeSequence",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |ctx, a| {
        let seq = sequence(ctx, a)?;
        ctx.detached_value(|| seq.len())?
            .map(Value::int_u64)
            .map_err(overflow)
    },
);

pub static PRIME_SEQUENCE_BOOL: Op = Op::method(
    "PrimeSequence.__bool__",
    "sympy_bela.ext.native.PrimeSequence.__bool__",
    "PrimeSequence",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |ctx, a| Ok(Value::Bool(!sequence(ctx, a)?.is_empty())),
);

pub static PRIME_SEQUENCE_ITER: Op = Op::method(
    "PrimeSequence.__iter__",
    "sympy_bela.ext.native.PrimeSequence.__iter__",
    "PrimeSequence",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |ctx, a| prime_iter(sequence(ctx, a)?.iter()),
);

pub static PRIMES_SET_ITER: Op = Op::method(
    "PrimesType.__iter__",
    "sympy_bela.ext.native.PrimesType.__iter__",
    "PrimesType",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |_, _| prime_iter(ng::PrimeRange::new(BigInt::from(2), None)),
);

fn prime_iter(mut iter: ng::PrimeRange) -> Result<Value> {
    Ok(Value::iter(move || Ok(iter.next().map(int_val))))
}

pub static PRIME_SEQUENCE_ITEM: Op = Op::method(
    "PrimeSequence.__getitem__",
    "sympy_bela.ext.native.PrimeSequence.__getitem__",
    "PrimeSequence",
    &[pos("self", Ty::Basic), pos("index", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let mut i = index(ctx, &a.value(1))?;
        let seq = sequence(ctx, a)?;
        ctx.detached(|| {
            if i.is_negative() {
                i += seq.len().map_err(overflow)?;
            }
            let out_of_range = || Error::Index("prime sequence index out of range".into());
            let i = i.to_u64().ok_or_else(out_of_range)?;
            seq.get(i)
                .map_err(overflow)?
                .map(int_val)
                .ok_or_else(|| out_of_range().into())
        })
    },
);
