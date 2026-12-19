//! `perfect_power` and `multiplicity` (`sympy.ntheory.factor_`).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Error, Func, Node, Number};
use bela_ntheory::factor as nf;

use super::super::{as_int, int_val, ve};
use super::rational_expr;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static PERFECT_POWER: Op = Op::function(
    "perfect_power",
    "sympy.ntheory.factor_.perfect_power",
    &[
        pos("n", Ty::Any),
        opt("candidates", Ty::Any, Lit::None),
        opt("big", Ty::Any, Lit::Bool(true)),
        opt("factor", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    perfect_power,
);

fn perfect_power(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (n, cands) = (a.value(0), a.value(1));
    let read_candidates = |ctx: &Ctx<'_>| -> Result<Option<Vec<BigInt>>> {
        if cands.is_none() {
            return Ok(None);
        }
        let items = match &cands {
            Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => xs.clone(),
            v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(v)
                )))
            })?,
        };
        items
            .iter()
            .map(|i| as_int(ctx, i))
            .collect::<Result<_>>()
            .map(Some)
    };
    let candidates = read_candidates(ctx)?;
    let (p, q) = match &n {
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => (i.to_big(), BigInt::one()),
            Some(Number::Rational(r)) => (r.numer().to_big(), r.denom().to_big()),
            _ => match negated_int(ctx, &n, &candidates)? {
                Some(p) => (p, BigInt::one()),
                None => return Ok(Value::Bool(false)),
            },
        },
        Value::Int(i) => (i.to_big(), BigInt::one()),
        _ => match negated_int(ctx, &n, &candidates)? {
            Some(p) => (p, BigInt::one()),
            None => return Ok(Value::Bool(false)),
        },
    };
    let cands = candidates
        .map(|c| {
            c.iter()
                .map(|i| {
                    i.to_u64().ok_or_else(|| {
                        NativeError::Core(Error::Overflow(if i.is_negative() {
                            "can't convert negative int to unsigned".into()
                        } else {
                            "int too big to convert".into()
                        }))
                    })
                })
                .collect::<Result<Vec<u64>>>()
        })
        .transpose()?;
    let big = ctx.truthy(&a.value(2))?;
    let factor = ctx.truthy(&a.value(3))?;
    let Some(((bp, bq), e)) = nf::perfect_power_rational(&p, &q, cands.as_deref(), big, factor)
    else {
        return Ok(Value::Bool(false));
    };
    let base = if q.is_one() {
        int_val(bp)
    } else {
        Value::Expr(rational_expr(ctx.core, bp, bq)?)
    };
    Ok(Value::Tuple(vec![base, Value::int(e as i64)]))
}

/// SymPy's `if n < 0: ... n = -n` then `as_int(n)` for an argument that
/// is not a SymPy rational: the integer, negated back (the engine reads
/// the sign itself), None for SymPy's `False` (a negative `n` and no odd
/// candidate), or SymPy's error.
fn negated_int(ctx: &Ctx<'_>, n: &Value, cands: &Option<Vec<BigInt>>) -> Result<Option<BigInt>> {
    let negative = match n {
        Value::Float(x) => *x < 0.0,
        Value::Bool(_) => false,
        Value::Expr(e) => ctx.host.lt(e, &ctx.core.zero())?,
        _ => false,
    };
    if negative {
        if let Some(c) = cands
            && !c.iter().any(|i| i.is_odd())
        {
            return Ok(None);
        }
        let m = match n {
            Value::Float(x) => Value::Float(-x),
            Value::Expr(e) => Value::Expr(ctx.core.neg(e)?),
            v => v.clone(),
        };
        return Ok(Some(-as_int(ctx, &m)?));
    }
    as_int(ctx, n).map(Some)
}

pub static MULTIPLICITY: Op = Op::function(
    "multiplicity",
    "sympy.ntheory.factor_.multiplicity",
    &[pos("p", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    multiplicity,
);

fn multiplicity(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (pv, nv) = (a.value(0), a.value(1));
    let ints = as_int(ctx, &pv).and_then(|p| Ok((p, as_int(ctx, &nv)?)));
    let (p, n) = match ints {
        Ok(pn) => pn,
        Err(NativeError::Core(Error::InvalidArgument(_))) => {
            return multiplicity_rational(ctx, &pv, &nv);
        }
        Err(e) => return Err(e),
    };
    multiplicity_int(&p, &n).map(int_val)
}

fn multiplicity_int(p: &BigInt, n: &BigInt) -> Result<BigInt> {
    if n.is_zero() {
        return Err(ve(format!(
            "no such integer exists: multiplicity of {n} is not-defined"
        )));
    }
    if *p < BigInt::from(2) {
        return Err(ve("factor must be > 1".into()));
    }
    Ok(BigInt::from(
        nf::multiplicity(p, n).map_err(ve)?.unwrap_or(0),
    ))
}

/// A SymPy `Integer`/`Rational` or a Python `int` as `(p, q)`.
fn rational_parts(v: &Value) -> Option<(BigInt, BigInt)> {
    match v {
        Value::Int(i) => Some((i.to_big(), BigInt::one())),
        Value::Bool(b) => Some((BigInt::from(u8::from(*b)), BigInt::one())),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Some((i.to_big(), BigInt::one())),
            Some(Number::Rational(r)) => Some((r.numer().to_big(), r.denom().to_big())),
            _ => None,
        },
        _ => None,
    }
}

fn multiplicity_rational(ctx: &Ctx<'_>, pv: &Value, nv: &Value) -> Result<Value> {
    if let (Some((pp, pq)), Some((np, nq))) = (rational_parts(pv), rational_parts(nv)) {
        let m = |a: &BigInt, b: &BigInt| multiplicity_int(a, b);
        let r = if pq.is_one() {
            if np.is_one() {
                -m(&pp, &nq)?
            } else {
                m(&pp, &np)? - m(&pp, &nq)?
            }
        } else if pp.is_one() {
            m(&pq, &nq)?
        } else {
            let like = m(&pp, &np)?.min(m(&pq, &nq)?);
            let cross = m(&pq, &np)?.min(m(&pp, &nq)?);
            like - cross
        };
        return Ok(int_val(r));
    }
    // `multiplicity(p, factorial(k))` for an integer `p` and `k >= 0`.
    let p_int = matches!(pv, Value::Int(_))
        || matches!(pv, Value::Expr(e) if matches!(e.as_number(), Some(Number::Integer(_))));
    if p_int
        && let Value::Expr(e) = nv
        && let Node::Func(Func::Factorial, args) = e.node()
        && let Some(Number::Integer(k)) = args[0].as_number()
        && !k.to_big().is_negative()
    {
        let p = rational_parts(pv).expect("an integer").0;
        return nf::multiplicity_in_factorial(&p, &k.to_big())
            .map(int_val)
            .map_err(ve);
    }
    Err(ve(format!(
        "expecting ints or fractions, got {} and {}",
        ctx.host.to_str(pv)?,
        ctx.host.to_str(nv)?
    )))
}

pub static MULTIPLICITY_IN_FACTORIAL: Op = Op::function(
    "multiplicity_in_factorial",
    "sympy.ntheory.factor_.multiplicity_in_factorial",
    &[pos("p", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let p = as_int(ctx, &a.value(0))?;
        let n = as_int(ctx, &a.value(1))?;
        bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nf::multiplicity_in_factorial(&p, &n))
            .map(int_val)
            .map_err(ve)
    },
);
