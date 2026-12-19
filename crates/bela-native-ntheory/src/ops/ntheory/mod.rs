//! `sympy.ntheory`: primality tests and prime generation
//! (`primetest`, `generate`, the digital roots of `factor_`) over
//! `bela_ntheory`, with SymPy's reading of the arguments (`as_int`,
//! `int()`, `as_int(ceiling(n))`) and its `ValueError`s.

use num_bigint::BigInt;
use num_traits::{FromPrimitive, One, Signed, ToPrimitive, Zero};
use bela_core::{Error, Integer, Number};
use bela_ntheory::factor as nf;
use bela_ntheory::generate as ng;
use bela_ntheory::primetest as nt;
use bela_ntheory::residue as nr;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub mod algorithms;
pub mod contfrac;
pub mod factor;
pub mod factor_cache;
pub mod generate;
pub mod misc;
pub mod prime_sequences;
pub mod residue;
pub mod sieve;
pub use algorithms::*;
pub use contfrac::*;
pub use factor::*;
pub use generate::*;
pub use misc::*;
pub use prime_sequences::*;
pub use residue::*;
pub use sieve::*;

pub use crate::integer_input::{as_int, not_an_integer, value_error};

/// Python's `int(v)`.
pub fn int_of(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(i) => Ok(i.to_big()),
        _ => Ok(ctx.host.int(v)?.to_big()),
    }
}

/// `operator.index(v)` (an argument the binding read as an integer).
pub fn index(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(i) => Ok(i.to_big()),
        Value::Bool(b) => Ok(BigInt::from(u8::from(*b))),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Ok(i.to_big()),
            _ => Err(cannot_interpret(ctx, v)),
        },
        Value::Foreign(_) if ctx.host.has_attr(v, "__index__") => Ok(ctx.host.int(v)?.to_big()),
        _ => Err(cannot_interpret(ctx, v)),
    }
}

pub fn cannot_interpret(ctx: &Ctx<'_>, v: &Value) -> NativeError {
    NativeError::Core(Error::Type(format!(
        "'{}' object cannot be interpreted as an integer",
        ctx.host.type_name(v)
    )))
}

/// `as_int(ceiling(a))` (`generate`'s `_as_int_ceiling`): an `int` as is,
/// else the ceiling of a rational or float SymPy number.
pub fn ceiling_int(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    if let Value::Int(i) = v {
        return Ok(i.to_big());
    }
    if let Value::Bool(b) = v {
        return Ok(BigInt::from(u8::from(*b)));
    }
    let e = ctx.sympify_expr(v)?;
    match e.as_number() {
        Some(Number::Integer(i)) => Ok(i.to_big()),
        Some(Number::Rational(r)) => {
            let (p, q) = (r.numer().to_big(), r.denom().to_big());
            Ok(-(-p).div_floor(&q))
        }
        // `math.ceil(float(a))`.
        Some(f @ Number::Float(_)) => {
            let x = f.to_f64();
            if x.is_nan() {
                return Err(value_error("cannot convert float NaN to integer"));
            }
            BigInt::from_f64(x.ceil()).ok_or_else(|| {
                NativeError::Core(Error::Overflow(
                    "cannot convert float infinity to integer".into(),
                ))
            })
        }
        // `ceiling(a)`, then `as_int` of it (`ceiling(sqrt(2))` is 2;
        // `ceiling(x)` stays and is not an integer).
        _ => {
            let c = ctx.core.func(bela_core::Func::Ceiling, &[e])?;
            match c.as_number() {
                Some(Number::Integer(i)) => Ok(i.to_big()),
                _ => Err(value_error(format!(
                    "{} is not an integer",
                    ctx.host.to_str(&Value::Expr(c))?
                ))),
            }
        }
    }
}

/// Python's `x % p` of a float and an int.
pub fn float_mod(x: f64, p: f64) -> Result<Value> {
    if p == 0.0 {
        return Err(NativeError::Core(Error::ZeroDivision(
            "float modulo by zero".into(),
        )));
    }
    let mut r = x % p;
    if r != 0.0 && (r < 0.0) != (p < 0.0) {
        r += p;
    }
    Ok(Value::Float(r))
}

pub fn ve(m: String) -> NativeError {
    value_error(m)
}

pub fn int_val(n: BigInt) -> Value {
    Value::Int(Integer::from_big(n))
}

/// A count argument the engine takes as a `u64` (a negative or zero
/// value has the engine's own message).
pub fn count(n: &BigInt) -> Result<u64> {
    if !n.is_positive() {
        return Ok(0);
    }
    n.to_u64().ok_or_else(|| {
        NativeError::Core(Error::Overflow(
            "Python int too large to convert to C unsigned long".into(),
        ))
    })
}

macro_rules! unary {
    ($($stat:ident $name:ident $module:literal $param:literal => $f:expr;)*) => {$(
        pub static $stat: Op = Op::function(
            stringify!($name),
            concat!("sympy.ntheory.", $module, ".", stringify!($name)),
            &[pos($param, Ty::Any)],
            Ty::Any,
            {
                fn kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
                    let n = as_int(ctx, &a.value(0))?;
                    #[allow(clippy::redundant_closure_call)]
                    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || ($f)(&n))
                }
                kernel
            },
        );
    )*};
}

macro_rules! binary {
    ($($stat:ident $name:ident $module:literal ($p:literal, $q:literal) => $f:expr;)*) => {$(
        pub static $stat: Op = Op::function(
            stringify!($name),
            concat!("sympy.ntheory.", $module, ".", stringify!($name)),
            &[pos($p, Ty::Any), pos($q, Ty::Any)],
            Ty::Any,
            {
                fn kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
                    let n = as_int(ctx, &a.value(0))?;
                    let b = as_int(ctx, &a.value(1))?;
                    #[allow(clippy::redundant_closure_call)]
                    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || ($f)(&n, &b))
                }
                kernel
            },
        );
    )*};
}

/// `isprime(n)`. The primality test never reads SymPy's factor cache, so
/// no factor-cache scope is opened for it (each call would pay for one).
pub static ISPRIME: Op = Op::function(
    "isprime",
    "sympy.ntheory.primetest.isprime",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx: &Ctx<'_>, a: &Args| Ok(Value::Bool(nt::isprime(&as_int(ctx, &a.value(0))?))),
);

unary! {
    IS_MERSENNE_PRIME is_mersenne_prime "primetest" "n" =>
        |n: &BigInt| nt::is_mersenne_prime(n).map(Value::Bool).map_err(ve);
    PROTH_TEST proth_test "primetest" "n" => |n: &BigInt| nt::proth_test(n).map(Value::Bool).map_err(ve);
    IS_EXTRA_STRONG_LUCAS_PRP is_extra_strong_lucas_prp "primetest" "n" =>
        |n: &BigInt| Ok(Value::Bool(nt::is_extra_strong_lucas_prp(n)));
    IS_STRONG_LUCAS_PRP is_strong_lucas_prp "primetest" "n" => |n: &BigInt| {
        if *n < BigInt::from(2) {
            return Ok(Value::Bool(false));
        }
        nt::is_strong_selfridge_prp(n).map(Value::Bool).map_err(ve)
    };
    IS_LUCAS_PRP is_lucas_prp "primetest" "n" => |n: &BigInt| {
        if *n < BigInt::from(2) {
            return Ok(Value::Bool(false));
        }
        nt::is_selfridge_prp(n).map(Value::Bool).map_err(ve)
    };
    PRIME prime "generate" "nth" => |n: &BigInt| {
        // SymPy grows the global sieve to `8*n` for a small `n` past it.
        if let Some(k) = n.to_i128().filter(|k| (1..1000).contains(k)) {
            let mut s = crate::sieve::global().lock();
            if k > s.list.len() as i128 {
                s.extend(8 * k).map_err(crate::sieve::sieve_error)?;
            }
            if let Some(p) = s.list.get(k as usize - 1) {
                return Ok(Value::int_u64(*p));
            }
        }
        ng::prime(count(n)?).map(int_val).map_err(ve)
    };
    COMPOSITE composite "generate" "nth" => |n: &BigInt| ng::composite(count(n)?).map(int_val).map_err(ve);
}

binary! {
    IS_EULER_PSEUDOPRIME is_euler_pseudoprime "primetest" ("n", "a") => |n: &BigInt, a: &BigInt| {
        if let (Some(n), Some(a)) = (n.to_u64(), a.to_u64()) {
            return nt::is_euler_pseudoprime_u64(n, a).map(Value::Bool).map_err(ve);
        }
        nt::is_euler_pseudoprime(n, a).map(Value::Bool).map_err(ve)
    };
    IS_FERMAT_PSEUDOPRIME is_fermat_pseudoprime "primetest" ("n", "a") => |n: &BigInt, a: &BigInt| {
        if a.is_one() {
            return Ok(Value::Bool(*n == BigInt::from(2) || n.is_odd()));
        }
        nt::is_fermat_prp(n, a).map(Value::Bool).map_err(ve)
    };
    IS_EULER_JACOBI_PSEUDOPRIME is_euler_jacobi_pseudoprime "primetest" ("n", "a") => |n: &BigInt, a: &BigInt| {
        if a.is_one() {
            return Ok(Value::Bool(*n == BigInt::from(2) || n.is_odd()));
        }
        nt::is_euler_prp(n, a).map(Value::Bool).map_err(ve)
    };
    DRM drm "factor_" ("n", "b") => |n: &BigInt, b: &BigInt| nf::drm(n, b).map(int_val).map_err(ve);
    DRA dra "factor_" ("n", "b") => |n: &BigInt, b: &BigInt| nf::dra(n, b).map(int_val).map_err(ve);
    N_ORDER n_order "residue_ntheory" ("a", "n") =>
        |a: &BigInt, n: &BigInt| nr::n_order(a, n).map(int_val).map_err(ve);
    IS_PRIMITIVE_ROOT is_primitive_root "residue_ntheory" ("a", "p") =>
        |a: &BigInt, p: &BigInt| nr::is_primitive_root(a, p).map(Value::Bool).map_err(ve);
    IS_QUAD_RESIDUE is_quad_residue "residue_ntheory" ("a", "p") =>
        |a: &BigInt, p: &BigInt| nr::is_quad_residue(a, p).map(Value::Bool).map_err(ve);
}

// The factorizations below read and fill SymPy's `factor_cache`.
unary! {
    IS_PERFECT is_perfect "factor_" "n" => |n: &BigInt| nf::is_perfect(n).map(Value::Bool).map_err(ve);
    IS_ABUNDANT is_abundant "factor_" "n" => |n: &BigInt| nf::is_abundant(n).map(Value::Bool).map_err(ve);
    IS_DEFICIENT is_deficient "factor_" "n" => |n: &BigInt| nf::is_deficient(n).map(Value::Bool).map_err(ve);
    QUADRATIC_RESIDUES quadratic_residues "residue_ntheory" "p" =>
        |p: &BigInt| nr::quadratic_residues(p).map(ints).map_err(ve);
}

/// A list of `int`s.
pub fn ints(v: Vec<BigInt>) -> Value {
    Value::List(v.into_iter().map(int_val).collect())
}

use num_integer::Integer as _;

pub static PRIMITIVE_ROOT: Op = Op::function(
    "primitive_root",
    "sympy.ntheory.residue_ntheory.primitive_root",
    &[pos("p", Ty::Any), opt("smallest", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    primitive_root,
);

pub fn primitive_root(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = as_int(ctx, &a.value(0))?;
    let r = bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || {
        nr::primitive_root_with(&p, || ctx.truthy(&a.value(1)), ve)
    })?;
    Ok(r.map_or(Value::None, int_val))
}

pub static SQRT_MOD: Op = Op::function(
    "sqrt_mod",
    "sympy.ntheory.residue_ntheory.sqrt_mod",
    &[
        pos("a", Ty::Any),
        pos("p", Ty::Any),
        opt("all_roots", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    sqrt_mod,
);

pub fn sqrt_mod(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let all = ctx.truthy(&a.value(2))?;
    let (x, p) = if all {
        (as_int(ctx, &a.value(0))?, as_int(ctx, &a.value(1))?)
    } else {
        let p = as_int(ctx, &a.value(1))?;
        (as_int(ctx, &a.value(0))?, p)
    };
    sqrt_mod_ints(ctx, x, p, all)
}

/// `sqrt_mod(a, p, all_roots)` of integers.
pub fn sqrt_mod_ints(ctx: &Ctx<'_>, x: BigInt, p: BigInt, all: bool) -> Result<Value> {
    if p.is_zero() {
        return Err(NativeError::Core(Error::ZeroDivision(
            "division by zero".into(),
        )));
    }
    let r = bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nr::sqrt_mod(&x, &p, all))
        .map_err(ve)?;
    if all {
        return Ok(ints(r));
    }
    Ok(r.into_iter().next().map_or(Value::None, int_val))
}

pub static IS_NTHPOW_RESIDUE: Op = Op::function(
    "is_nthpow_residue",
    "sympy.ntheory.residue_ntheory.is_nthpow_residue",
    &[pos("a", Ty::Any), pos("n", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    is_nthpow_residue,
);

pub fn is_nthpow_residue(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `a = a % m` (Python's operator), then `as_int` of each.
    let (x, m) = (a.value(0), a.value(2));
    let x = match (&x, &m) {
        (Value::Int(x), Value::Int(m)) if !m.is_zero() => {
            int_val(x.to_big().mod_floor(&m.to_big()))
        }
        (Value::Int(_), Value::Int(_)) => {
            return Err(NativeError::Core(Error::ZeroDivision(
                "integer modulo by zero".into(),
            )));
        }
        (Value::Float(x), Value::Int(m)) => float_mod(*x, m.to_f64())?,
        _ => ctx.host.rem(ctx.core, &x, &m)?,
    };
    let x = as_int(ctx, &x)?;
    let n = as_int(ctx, &a.value(1))?;
    let m = as_int(ctx, &m)?;
    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nr::is_nthpow_residue(&x, &n, &m))
        .map(Value::Bool)
        .map_err(ve)
}

pub static CORE: Op = Op::function(
    "core",
    "sympy.ntheory.factor_.core",
    &[pos("n", Ty::Any), opt("t", Ty::Any, Lit::Int(2))],
    Ty::Any,
    core,
);

pub fn core(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = as_int(ctx, &a.value(0))?;
    let t = as_int(ctx, &a.value(1))?;
    if !n.is_positive() {
        return Err(value_error("n must be a positive integer"));
    }
    if t <= BigInt::one() {
        return Err(value_error("t must be >= 2"));
    }
    let t = count(&t)?;
    Ok(int_val(bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nf::core(&n, t))))
}

/// `udivisors`/`antidivisors(n, generator=False)`: of `as_int(abs(n))`,
/// sorted, or an iterator over them.
pub fn divisor_list(ctx: &Ctx<'_>, a: &Args, f: fn(&BigInt) -> Vec<BigInt>) -> Result<Value> {
    let n = a.value(0);
    let n = match &n {
        Value::Int(i) => i.to_big().abs(),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => i.to_big().abs(),
            _ => as_int(
                ctx,
                &Value::Expr(
                    ctx.core
                        .func(bela_core::Func::Abs, std::slice::from_ref(e))?,
                ),
            )?,
        },
        Value::Float(x) => as_int(ctx, &Value::Float(x.abs()))?,
        v => as_int(ctx, v)?,
    };
    let mut rv = bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || f(&n));
    if ctx.truthy(&a.value(1))? {
        let mut it = rv.into_iter();
        let next: crate::value::NativeIter = Box::new(move || Ok(it.next().map(int_val)));
        return Ok(Value::iter(next));
    }
    rv.sort();
    Ok(ints(rv))
}

pub static UDIVISORS: Op = Op::function(
    "udivisors",
    "sympy.ntheory.factor_.udivisors",
    &[
        pos("n", Ty::Any),
        opt("generator", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| divisor_list(ctx, a, nf::udivisors),
);

pub static ANTIDIVISORS: Op = Op::function(
    "antidivisors",
    "sympy.ntheory.factor_.antidivisors",
    &[
        pos("n", Ty::Any),
        opt("generator", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| divisor_list(ctx, a, nf::antidivisors),
);

pub static NEXTPRIME: Op = Op::function(
    "nextprime",
    "sympy.ntheory.generate.nextprime",
    &[pos("n", Ty::Any), opt("ith", Ty::Any, Lit::Int(1))],
    Ty::Any,
    nextprime,
);

pub fn nextprime(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = int_of(ctx, &a.value(0))?;
    let i = as_int(ctx, &a.value(1))?;
    if !i.is_positive() {
        return Err(value_error("ith should be positive"));
    }
    Ok(int_val(ng::nextprime_ith(&n, count(&i)?)))
}

pub static PREVPRIME: Op = Op::function(
    "prevprime",
    "sympy.ntheory.generate.prevprime",
    &[pos("n", Ty::Any)],
    Ty::Any,
    prevprime,
);

pub fn prevprime(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = ceiling_int(ctx, &a.value(0))?;
    ng::prevprime(&n).map(int_val).map_err(ve)
}

pub static COMPOSITEPI: Op = Op::function(
    "compositepi",
    "sympy.ntheory.generate.compositepi",
    &[pos("n", Ty::Any)],
    Ty::Any,
    compositepi,
);

pub fn compositepi(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = int_of(ctx, &a.value(0))?;
    ng::compositepi(&n).map(int_val).map_err(ve)
}

pub static PRIMORIAL: Op = Op::function(
    "primorial",
    "sympy.ntheory.generate.primorial",
    &[pos("n", Ty::Any), opt("nth", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    primorial,
);

pub fn primorial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let nth = ctx.truthy(&a.value(1))?;
    let n = if nth {
        as_int(ctx, &a.value(0))?
    } else {
        int_of(ctx, &a.value(0))?
    };
    if n < BigInt::one() {
        return Err(value_error("primorial argument must be >= 1"));
    }
    ng::primorial(count(&n)?, nth).map(int_val).map_err(ve)
}

pub static IS_SQUARE: Op = Op::function(
    "is_square",
    "sympy.ntheory.primetest.is_square",
    &[pos("n", Ty::Any), opt("prep", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    is_square,
);

pub fn is_square(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = if ctx.truthy(&a.value(1))? {
        let n = as_int(ctx, &a.value(0))?;
        if n.is_negative() {
            return Ok(Value::Bool(false));
        }
        if n.is_zero() || n.is_one() {
            return Ok(Value::Bool(true));
        }
        n
    } else {
        index(ctx, &a.value(0))?
    };
    Ok(Value::Bool(nt::is_square(&n)))
}

pub static MR: Op = Op::function(
    "mr",
    "sympy.ntheory.primetest.mr",
    &[pos("n", Ty::Any), pos("bases", Ty::Any)],
    Ty::Any,
    mr,
);

pub fn mr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = as_int(ctx, &a.value(0))?;
    let bases = a.value(1);
    let items = match &bases {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        })?,
    };
    let bases = items
        .iter()
        .map(|b| int_of(ctx, b))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Bool(nt::mr(&n, &bases)))
}

pub static BINOMIAL_MOD: Op = Op::function(
    "binomial_mod",
    "sympy.ntheory.residue_ntheory.binomial_mod",
    &[pos("n", Ty::Any), pos("m", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    binomial_mod,
);

pub fn binomial_mod(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = as_int(ctx, &a.value(0))?;
    let m = as_int(ctx, &a.value(1))?;
    let k = as_int(ctx, &a.value(2))?;
    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nr::binomial_mod(&n, &m, &k))
        .map(int_val)
        .map_err(ve)
}

pub static QUADRATIC_CONGRUENCE: Op = Op::function(
    "quadratic_congruence",
    "sympy.ntheory.residue_ntheory.quadratic_congruence",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    quadratic_congruence,
);

pub fn quadratic_congruence(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = as_int(ctx, &a.value(0))?;
    let b = as_int(ctx, &a.value(1))?;
    let c = as_int(ctx, &a.value(2))?;
    let n = as_int(ctx, &a.value(3))?;
    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nr::quadratic_congruence(&x, &b, &c, &n))
        .map(ints)
        .map_err(ve)
}

pub static DISCRETE_LOG: Op = Op::function(
    "discrete_log",
    "sympy.ntheory.residue_ntheory.discrete_log",
    &[
        pos("n", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        opt("order", Ty::Any, Lit::None),
        opt("prime_order", Ty::Any, Lit::None),
    ],
    Ty::Any,
    discrete_log,
);

pub fn discrete_log(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = as_int(ctx, &a.value(0))?;
    let x = as_int(ctx, &a.value(1))?;
    let b = as_int(ctx, &a.value(2))?;
    let order = match a.value(3) {
        Value::None => None,
        v => Some(as_int(ctx, &v)?),
    };
    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || nr::discrete_log(&n, &x, &b, order.as_ref()))
        .map(int_val)
        .map_err(ve)
}

pub static CONTINUED_FRACTION_PERIODIC: Op = Op::function(
    "continued_fraction_periodic",
    "sympy.ntheory.continued_fraction.continued_fraction_periodic",
    &[
        pos("p", Ty::Any),
        pos("q", Ty::Any),
        opt("d", Ty::Any, Lit::Int(0)),
        opt("s", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    continued_fraction_periodic,
);

pub fn continued_fraction_periodic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut v = Vec::with_capacity(4);
    for i in 0..4 {
        v.push(as_int(ctx, &a.value(i))?);
    }
    let (terms, period) =
        bela_ntheory::continued_fraction::continued_fraction_periodic(&v[0], &v[1], &v[2], &v[3])
            .map_err(ve)?;
    // SymPy's terms are `floor(x)` and `(p + sqrt(d))//q`: Integers.
    let integer = |n: BigInt| Value::Expr(ctx.core.number(Number::Integer(Integer::from_big(n))));
    let mut out: Vec<Value> = terms.into_iter().map(integer).collect();
    if !period.is_empty() {
        out.push(Value::List(period.into_iter().map(integer).collect()));
    }
    Ok(Value::List(out))
}
pub mod ecm_point9;
pub mod egyptian8;
