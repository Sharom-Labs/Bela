//! The factoring algorithms run alone (`ecm`, `qs`, `qs_factor`),
//! `pi_hex_digits`, `is_gaussian_prime`, `count_digits` and
//! `multinomial_coefficients_iterator`, over `bela_ntheory`.

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{ToPrimitive, Zero};
use bela_core::Error;
use bela_ntheory::{bbp, ecm, multinomial as mn, qs};

use super::generate::lazy;
use super::{as_int, index, int_of, int_val, value_error, ve};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// Narrow a validated integer to the kernel's unsigned word.
fn word(i: &BigInt) -> Result<u64> {
    i.to_u64().ok_or_else(|| {
        NativeError::Core(Error::Overflow(if i < &BigInt::zero() {
            "can't convert negative int to unsigned".into()
        } else {
            "int too big to convert".into()
        }))
    })
}

pub static ECM: Op = Op::function(
    "ecm",
    "sympy.ntheory.ecm.ecm",
    &[
        pos("n", Ty::Any),
        opt("B1", Ty::Any, Lit::Int(10000)),
        opt("B2", Ty::Any, Lit::Int(100000)),
        opt("max_curve", Ty::Any, Lit::Int(200)),
        opt("seed", Ty::Any, Lit::Int(1234)),
    ],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        let b1 = index(ctx, &a.value(1))?;
        if b1.is_odd() {
            return Err(value_error("both bounds must be even"));
        }
        let b2 = index(ctx, &a.value(2))?;
        if b2.is_odd() {
            return Err(value_error("both bounds must be even"));
        }
        let (b1, b2, curves) = (word(&b1)?, word(&b2)?, word(&index(ctx, &a.value(3))?)?);
        let seed = index(ctx, &a.value(4))?;
        // SymPy's trial division runs `sieve.primerange(2, 100000)`: the
        // engine's `ecm` grows the shared sieve.
        let fs = ctx
            .detached_value(|| ecm::ecm(&n, b1, b2, curves, &seed))?
            .map_err(ve)?;
        let mut out: Vec<BigInt> = vec![];
        for p in fs {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        Ok(Value::Set(out.into_iter().map(int_val).collect()))
    },
);

fn qs_pairs(ctx: &Ctx<'_>, a: &crate::bind::Args) -> Result<Vec<(Value, Value)>> {
    let n = int_of(ctx, &a.value(0))?;
    if n < BigInt::from(2) {
        return Err(value_error("N should be greater than 1"));
    }
    let bound = int_of(ctx, &a.value(1))?.to_u64().unwrap_or(0);
    let m = int_of(ctx, &a.value(2))?;
    let m = m
        .to_i64()
        .unwrap_or(if m.sign() == num_bigint::Sign::Minus {
            -1
        } else {
            i64::MAX
        });
    let err = ctx.host.float(&a.value(3))?;
    let seed = int_of(ctx, &a.value(4))?;
    let fs = ctx
        .detached_value(|| qs::qs_factor(&n, bound, m, err, &seed))?
        .map_err(|e| match e.as_str() {
            qs::QS_OVERFLOW => NativeError::Core(bela_core::Error::Overflow(
                "cannot fit 'int' into an index-sized integer".into(),
            )),
            qs::QS_MEMORY => NativeError::Memory,
            "empty range in randint(0, -1)" if ctx.host.cpython_minor() < 14 => ve(
                bela_native_ntheory_support::random_defaults::empty_randint(
                    ctx.host.cpython_minor(),
                    &0.into(),
                    &(-1).into(),
                ),
            ),
            _ => ve(e),
        })?;
    Ok(fs
        .0
        .into_iter()
        .map(|(p, e)| (int_val(p), Value::int(e as i64)))
        .collect())
}

const QS_PARAMS: &[crate::op::Param] = &[
    pos("N", Ty::Any),
    pos("prime_bound", Ty::Any),
    pos("M", Ty::Any),
    opt("ERROR_TERM", Ty::Any, Lit::Int(25)),
    opt("seed", Ty::Any, Lit::Int(1234)),
];

pub static QS: Op = Op::function("qs", "sympy.ntheory.qs.qs", QS_PARAMS, Ty::Any, |ctx, a| {
    Ok(Value::Set(
        qs_pairs(ctx, a)?.into_iter().map(|(p, _)| p).collect(),
    ))
});

pub static QS_FACTOR: Op = Op::function(
    "qs_factor",
    "sympy.ntheory.qs.qs_factor",
    QS_PARAMS,
    Ty::Any,
    |ctx, a| Ok(Value::Dict(qs_pairs(ctx, a)?)),
);

pub static PI_HEX_DIGITS: Op = Op::function(
    "pi_hex_digits",
    "sympy.ntheory.bbp_pi.pi_hex_digits",
    &[pos("n", Ty::Any), opt("prec", Ty::Any, Lit::Int(14))],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        let prec = as_int(ctx, &a.value(1))?;
        if n < BigInt::zero() {
            return Err(value_error("n cannot be negative"));
        }
        if prec < BigInt::zero() {
            return Err(value_error("prec cannot be negative"));
        }
        // SymPy's loops never finish past these limits; fail instead.
        let (n, prec) = bbp::pi_hex_digits_limits(&n, &prec)
            .map_err(|m| NativeError::Core(Error::Overflow(m)))?;
        Ok(Value::Str(
            ctx.detached_value(|| bbp::pi_hex_digits(n, prec))?.into(),
        ))
    },
);

/// `as_int(v, strict=False)`: `int(v)`, which must equal `v`.
fn as_int_loose(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    let not_int = || -> Result<NativeError> {
        Ok(value_error(format!(
            "{} is not an integer",
            ctx.host.to_str(v)?
        )))
    };
    let r = match int_of(ctx, v) {
        Ok(r) => r,
        Err(NativeError::Core(Error::Type(_))) => return Err(not_int()?),
        Err(NativeError::Core(Error::Foreign(f)))
            if matches!(f.kind(), bela_core::foreign::ExceptionKind::Type) =>
        {
            return Err(not_int()?);
        }
        Err(e) => return Err(e),
    };
    let diff = match v {
        Value::Int(_) | Value::Bool(_) => false,
        Value::Expr(e) => {
            let d = ctx.core.sub(
                e,
                &ctx.core.integer(bela_core::Integer::from_big(r.clone())),
            )?;
            ctx.truthy(&Value::Expr(d))?
        }
        v => {
            let d = ctx.host.binary_operator("-", v, &int_val(r.clone()))?;
            match d {
                Some(d) => ctx.truthy(&d)?,
                None => false,
            }
        }
    };
    if diff {
        return Err(not_int()?);
    }
    Ok(r)
}

pub static IS_GAUSSIAN_PRIME: Op = Op::function(
    "is_gaussian_prime",
    "sympy.ntheory.primetest.is_gaussian_prime",
    &[pos("num", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let num = ctx.sympify_expr(&a.value(0))?;
        let (re, im) = ctx.core.as_real_imag_pub(&num)?;
        let x = as_int_loose(ctx, &Value::Expr(re))?;
        let y = as_int_loose(ctx, &Value::Expr(im))?;
        Ok(Value::Bool(bela_ntheory::primetest::is_gaussian_prime(
            &x, &y,
        )))
    },
);

pub static COUNT_DIGITS: Op = Op::function(
    "count_digits",
    "sympy.ntheory.digits.count_digits",
    &[pos("n", Ty::Any), opt("b", Ty::Any, Lit::Int(10))],
    Ty::Any,
    |ctx, a| {
        let b = as_int(ctx, &a.value(1))?;
        let n = as_int(ctx, &a.value(0))?;
        if b < BigInt::from(2) {
            return Err(value_error("b must be greater than 1"));
        }
        // `multiset(digits(n, b))` without its leading `b` (or `-b`), in
        // first-occurrence order.
        let ds = bela_ntheory::digits(&n, &b);
        let mut counts: Vec<(BigInt, i64)> = vec![];
        for d in ds.into_iter().skip(1) {
            match counts.iter_mut().find(|(k, _)| *k == d) {
                Some(slot) => slot.1 += 1,
                None => counts.push((d, 1)),
            }
        }
        let items = counts
            .into_iter()
            .map(|(k, c)| (int_val(k), Value::int(c)))
            .collect();
        ctx.host.int_defaultdict(items)
    },
);

/// The items of a multinomial table, drawn one at a time.
type Table = std::vec::IntoIter<(Vec<u64>, BigInt)>;

pub static MULTINOMIAL_COEFFICIENTS_ITERATOR: Op = Op::function(
    "multinomial_coefficients_iterator",
    "sympy.ntheory.multinomial.multinomial_coefficients_iterator",
    &[
        pos("m", Ty::Any),
        pos("n", Ty::Any),
        opt("_tuple", Ty::Any, Lit::Name("tuple")),
    ],
    Ty::Any,
    |_, a| {
        let (m, n, tuple) = (a.value(0), a.value(1), a.value(2));
        let mut table: Option<(Table, bool)> = None;
        Ok(lazy(move |ctx| {
            if table.is_none() {
                let m = as_int(ctx, &m)?;
                let n = as_int(ctx, &n)?;
                let (mu, nu) = (m.to_usize().unwrap_or(0), n.to_u64().unwrap_or(0));
                // The keys are built by `_tuple` only on the co-lex path.
                let colex = !(m < BigInt::from(2) * &n || n == BigInt::from(1));
                // A negative m is `multinomial_coefficients(m, n)`'s
                // `{(n,): 1}`.
                let rows =
                    if m.sign() == num_bigint::Sign::Minus && n.sign() != num_bigint::Sign::Minus {
                        vec![(vec![nu], BigInt::from(1))]
                    } else {
                        mn::multinomial_coefficients_iterator(mu, nu)
                    };
                table = Some((rows.into_iter(), colex));
            }
            let (it, colex) = table.as_mut().expect("set above");
            let Some((k, v)) = it.next() else {
                return Ok(None);
            };
            let items: Vec<Value> = k.into_iter().map(|e| Value::int(e as i64)).collect();
            let key = if *colex && !ctx.host.is_builtin(&tuple, "tuple") {
                ctx.host.call(&tuple, vec![Value::List(items)])?
            } else {
                Value::Tuple(items)
            };
            Ok(Some(Value::Tuple(vec![key, int_val(v)])))
        }))
    },
);
