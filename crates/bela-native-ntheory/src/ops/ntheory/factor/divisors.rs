//! The divisor functions of `sympy.ntheory.factor_` (`divisors` and its
//! lazy generator, the counts, `smoothness`, the Carmichael numbers).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Error, Func, Integer, Number};
use bela_ntheory::factor as nf;

use super::super::{as_int, int_val, ints, ve};
use super::{Opts, factorint_value, key_eq, small_int, unsortable};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `as_int(abs(n))`.
fn abs_int(ctx: &Ctx<'_>, n: &Value) -> Result<BigInt> {
    Ok(match n {
        Value::Int(i) => i.to_big().abs(),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => i.to_big().abs(),
            _ => as_int(
                ctx,
                &Value::Expr(ctx.core.func(Func::Abs, std::slice::from_ref(e))?),
            )?,
        },
        Value::Float(x) => as_int(ctx, &Value::Float(x.abs()))?,
        v => as_int(ctx, v)?,
    })
}

/// `divisors(n, generator, proper)`: sorted, or SymPy's generator, which
/// factors `n` and reads `bool(proper)` at its first `next()`.
fn divisors_value(ctx: &Ctx<'_>, n: &Value, generator: &Value, proper: Value) -> Result<Value> {
    let n = abs_int(ctx, n)?;
    if ctx.truthy(generator)? {
        let mut inner = nf::Divisors::new(n, false);
        let mut proper = Some(proper);
        let mut done = false;
        return Ok(Value::iter(move || {
            if done {
                return Ok(None);
            }
            crate::iter_ctx(|ctx| {
                if let Some(p) = proper.take() {
                    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || inner.prepare());
                    match ctx.truthy(&p) {
                        Ok(b) => inner.set_proper(b),
                        Err(e) => {
                            done = true;
                            return Err(e);
                        }
                    }
                }
                let v = bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || inner.next());
                done = v.is_none();
                Ok(v.map(int_val))
            })
        }));
    }
    let proper = ctx.truthy(&proper)?;
    Ok(ints(bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nf::divisors(&n, proper))))
}

pub static DIVISORS: Op = Op::function(
    "divisors",
    "sympy.ntheory.factor_.divisors",
    &[
        pos("n", Ty::Any),
        opt("generator", Ty::Any, Lit::Bool(false)),
        opt("proper", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| divisors_value(ctx, &a.value(0), &a.value(1), a.value(2)),
);

pub static PROPER_DIVISORS: Op = Op::function(
    "proper_divisors",
    "sympy.ntheory.factor_.proper_divisors",
    &[
        pos("n", Ty::Any),
        opt("generator", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| divisors_value(ctx, &a.value(0), &a.value(1), Value::Bool(true)),
);

/// The integer of a value `factorint` reads as one (`as_int`; a `Mul`,
/// dict or factorial through `factorint` itself).
fn factor_keys(ctx: &Ctx<'_>, n: &Value) -> Result<Vec<(BigInt, BigInt)>> {
    let d = factorint_value(
        ctx,
        n,
        &Opts::default_with(Value::None, Value::Bool(false)),
        &Value::None,
        false,
    )?;
    let items = match d {
        Value::Dict(kv) => kv,
        v => match ctx.items(&v)? {
            Some(crate::context::Items::Mapping(kv)) => kv,
            _ => vec![],
        },
    };
    items
        .iter()
        .map(|(k, v)| {
            Ok((
                small_int(k).ok_or_else(|| unsortable(ctx, k))?,
                small_int(v).ok_or_else(|| unsortable(ctx, v))?,
            ))
        })
        .collect()
}

/// `divisor_count(n, modulus, proper)`: `0` (an `int`) or SymPy's
/// `Mul(*[v + 1 ...])` (an `Integer`).
fn divisor_count_value(ctx: &Ctx<'_>, n: &Value, modulus: &Value, proper: bool) -> Result<Value> {
    if !ctx.truthy(modulus)? {
        return Ok(Value::int(0));
    }
    let mut n = n.clone();
    let m = small_int(modulus);
    if m.as_ref().is_none_or(|m| !m.is_one()) {
        let (Some(nn), Some(m)) = (small_int(&n), m) else {
            return Err(NativeError::Core(Error::Type(format!(
                "unsupported operand type(s) for divmod(): '{}' and '{}'",
                ctx.host.type_name(&n),
                ctx.host.type_name(modulus)
            ))));
        };
        let (q, r) = nn.div_mod_floor(&m);
        if !r.is_zero() {
            return Ok(Value::int(0));
        }
        n = int_val(q);
    }
    if small_int(&n).is_some_and(|x| x.is_zero()) {
        return Ok(Value::int(0));
    }
    let mut c = BigInt::one();
    for (k, v) in factor_keys(ctx, &n)? {
        if k > BigInt::one() {
            c *= v + 1;
        }
    }
    if !c.is_zero() && proper {
        c -= 1;
    }
    Ok(Value::Expr(ctx.core.integer(Integer::from_big(c))))
}

pub static DIVISOR_COUNT: Op = Op::function(
    "divisor_count",
    "sympy.ntheory.factor_.divisor_count",
    &[
        pos("n", Ty::Any),
        opt("modulus", Ty::Any, Lit::Int(1)),
        opt("proper", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let proper = ctx.truthy(&a.value(2))?;
        divisor_count_value(ctx, &a.value(0), &a.value(1), proper)
    },
);

pub static PROPER_DIVISOR_COUNT: Op = Op::function(
    "proper_divisor_count",
    "sympy.ntheory.factor_.proper_divisor_count",
    &[pos("n", Ty::Any), opt("modulus", Ty::Any, Lit::Int(1))],
    Ty::Any,
    |ctx, a| divisor_count_value(ctx, &a.value(0), &a.value(1), true),
);

pub static UDIVISOR_COUNT: Op = Op::function(
    "udivisor_count",
    "sympy.ntheory.factor_.udivisor_count",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = a.value(0);
        if small_int(&n).is_some_and(|x| x.is_zero()) {
            return Ok(Value::int(0));
        }
        let k = factor_keys(ctx, &n)?
            .into_iter()
            .filter(|(p, _)| *p > BigInt::one())
            .count();
        Ok(int_val(BigInt::one() << k))
    },
);

pub static ANTIDIVISOR_COUNT: Op = Op::function(
    "antidivisor_count",
    "sympy.ntheory.factor_.antidivisor_count",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = abs_int(ctx, &a.value(0))?;
        if n <= BigInt::from(2) {
            return Ok(Value::int(0));
        }
        let c = bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nf::antidivisor_count(&n));
        Ok(Value::Expr(ctx.core.integer(Integer::from_big(c))))
    },
);

pub static SMOOTHNESS: Op = Op::function(
    "smoothness",
    "sympy.ntheory.factor_.smoothness",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = a.value(0);
        if small_int(&n).is_some_and(|x| x.is_one()) {
            return Ok(Value::Tuple(vec![Value::int(1), Value::int(1)]));
        }
        let fs = factor_keys(ctx, &n)?;
        let p = fs.iter().map(|(p, _)| p.clone()).max();
        let pp = fs
            .iter()
            .map(|(p, e)| num_traits::pow(p.clone(), e.to_usize().unwrap_or(0)))
            .max();
        match (p, pp) {
            (Some(p), Some(pp)) => Ok(Value::Tuple(vec![int_val(p), int_val(pp)])),
            _ => Err(ve("max() iterable argument is empty".into())),
        }
    },
);

pub static MERSENNE_PRIME_EXPONENT: Op = Op::function(
    "mersenne_prime_exponent",
    "sympy.ntheory.factor_.mersenne_prime_exponent",
    &[pos("nth", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        if n < BigInt::one() {
            return Err(ve(
                "nth must be a positive integer; mersenne_prime_exponent(1) == 2".into(),
            ));
        }
        if n > BigInt::from(51) {
            return Err(ve(
                "There are only 51 perfect numbers; nth must be less than or equal to 51".into(),
            ));
        }
        let i = n.to_usize().expect("1..=51") - 1;
        Ok(Value::int(
            bela_ntheory::primetest::MERSENNE_PRIME_EXPONENTS[i] as i64,
        ))
    },
);

/// `_divisor_sigma(n)` (SymPy's private helper over `factorint(n)`).
fn sigma(ctx: &Ctx<'_>, n: &Value) -> Result<BigInt> {
    let mut s = BigInt::one();
    for (p, e) in factor_keys(ctx, n)? {
        let e = e.to_usize().unwrap_or(0);
        s *= (num_traits::pow(p.clone(), e + 1) - 1) / (p - 1);
    }
    Ok(s)
}

pub static ABUNDANCE: Op = Op::function(
    "abundance",
    "sympy.ntheory.factor_.abundance",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = a.value(0);
        let sigma = int_val(sigma(ctx, &n)?);
        let twice = crate::raw_ops::binary(ctx, crate::Arith::Mul, &Value::int(2), &n)?;
        crate::raw_ops::binary(ctx, crate::Arith::Sub, &sigma, &twice)
    },
);

pub static IS_AMICABLE: Op = Op::function(
    "is_amicable",
    "sympy.ntheory.factor_.is_amicable",
    &[pos("m", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (m, n) = (a.value(0), a.value(1));
        if key_eq(ctx, &m, &n)? {
            return Ok(Value::Bool(false));
        }
        let total = crate::raw_ops::binary(ctx, crate::Arith::Add, &m, &n)?;
        let m_sigma = int_val(sigma(ctx, &m)?);
        if !key_eq(ctx, &total, &m_sigma)? {
            return Ok(Value::Bool(false));
        }
        Ok(Value::Bool(key_eq(
            ctx,
            &m_sigma,
            &int_val(sigma(ctx, &n)?),
        )?))
    },
);

pub static IS_CARMICHAEL: Op = Op::function(
    "is_carmichael",
    "sympy.ntheory.factor_.is_carmichael",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let value = a.value(0);
        if ctx.host.compare("<", &value, &Value::int(561))? {
            return Ok(Value::Bool(false));
        }
        // `n % 2 and not isprime(n) and all(...)` returns the actual
        // remainder on the short-circuit, preserving its numeric type.
        let remainder = crate::raw_ops::remainder(ctx, &value, &Value::int(2))?;
        if !ctx.truthy(&remainder)? {
            return Ok(remainder);
        }
        let n = as_int(ctx, &value)?;
        Ok(Value::Bool(
            bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || {
                bela_ntheory::is_carmichael(&n)
            }),
        ))
    },
);

pub static FIND_CARMICHAEL_NUMBERS_IN_RANGE: Op = Op::function(
    "find_carmichael_numbers_in_range",
    "sympy.ntheory.factor_.find_carmichael_numbers_in_range",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let x = as_int(ctx, &a.value(0))?;
        let y = as_int(ctx, &a.value(1))?;
        bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || bela_ntheory::find_carmichael_numbers_in_range(&x, &y))
            .map(ints)
            .map_err(ve)
    },
);

pub static FIND_FIRST_N_CARMICHAELS: Op = Op::function(
    "find_first_n_carmichaels",
    "sympy.ntheory.factor_.find_first_n_carmichaels",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        let k = n.to_usize().unwrap_or(0);
        Ok(ints(bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || {
            bela_ntheory::find_first_n_carmichaels(k)
        })))
    },
);
