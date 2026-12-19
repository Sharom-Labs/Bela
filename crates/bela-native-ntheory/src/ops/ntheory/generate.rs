//! `sympy.ntheory.generate`'s generators and random prime: `primerange`
//! and `cycle_length` (SymPy's generator functions, run lazily at each
//! `next()` with the drawing adapter's host), `randprime` (SymPy's module
//! random generator through [`Host::randint`](crate::Host::randint)) and
//! the deprecated `primepi`.

use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use bela_core::{Error, Func};
use bela_ntheory::generate as ng;

use super::{ceiling_int, int_of, int_val, ve};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// A generator whose body `step` runs at each `next()` with the drawing
/// adapter's host; the first error or the end finishes it.
pub fn lazy(mut step: impl FnMut(&Ctx<'_>) -> Result<Option<Value>> + Send + 'static) -> Value {
    let mut done = false;
    Value::iter(move || {
        if done {
            return Ok(None);
        }
        crate::iter_ctx(|ctx| {
            let r = step(ctx);
            if !matches!(r, Ok(Some(_))) {
                done = true;
            }
            r
        })
    })
}

fn type_error(m: String) -> NativeError {
    NativeError::Core(Error::Type(m))
}

pub static PRIMERANGE: Op = Op::function(
    "primerange",
    "sympy.ntheory.generate.primerange",
    &[pos("a", Ty::Any), opt("b", Ty::Any, Lit::None)],
    Ty::Any,
    |_, a| {
        let (x, y) = (a.value(0), a.value(1));
        let mut range: Option<Option<ng::PrimeRange>> = None;
        Ok(lazy(move |ctx| {
            if range.is_none() {
                range = Some(primerange_start(ctx, &x, &y)?);
            }
            Ok(match range.as_mut().expect("set above") {
                Some(r) => r.next().map(int_val),
                None => None,
            })
        }))
    },
);

/// The checks of `primerange(a, b)` before its first prime: None for an
/// empty range.
fn primerange_start(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<Option<ng::PrimeRange>> {
    let (a, b) = if b.is_none() {
        (Value::int(2), a.clone())
    } else {
        (a.clone(), b.clone())
    };
    let is_bool = |v: &Value| matches!(v, Value::Bool(_));
    let is_basic = |v: &Value| matches!(v, Value::Expr(_));
    // `bool >= Basic`: SymPy's comparison refuses a Python bool.
    if (is_bool(&a) && is_basic(&b)) || (is_bool(&b) && is_basic(&a)) {
        return Err(type_error(format!(
            "'>=' not supported between instances of '{}' and '{}'",
            ctx.host.type_name(&a),
            ctx.host.type_name(&b)
        )));
    }
    if ctx.host.compare(">=", &a, &b)? {
        return Ok(None);
    }
    // `sieve._list[-1]` of the global sieve both adapters share.
    let largest = match crate::sieve::global().lock().largest() {
        Some(p) => Value::int_u64(p),
        None => {
            return Err(NativeError::Core(Error::Index(
                "array index out of range".into(),
            )));
        }
    };
    let two = Value::int(2);
    let (lo, hi) = if ctx.host.compare("<=", &b, &largest)? {
        // Within the sieve: `sieve.primerange(a, b)`, which takes
        // `as_int(ceiling(a))` first (a bool reaches `-S.true`).
        if is_bool(&a) || is_bool(&b) {
            let v = if is_bool(&a) { &a } else { &b };
            return Err(type_error(format!(
                "bad operand type for unary -: 'Boolean{}'",
                ctx.host.to_str(v)?
            )));
        }
        let lo = ceiling_int(ctx, &a)?.max(num_bigint::BigInt::from(2));
        (lo, Some(ceiling_int(ctx, &b)?))
    } else {
        // Past the sieve: `a` is only compared (and stepped from).
        let lo = if ctx.host.compare(">", &a, &two)? {
            ceiling_int(ctx, &a)?
        } else {
            num_bigint::BigInt::from(2)
        };
        let hi = if ctx.host.eq(&b, &Value::Float(f64::INFINITY))? {
            None
        } else {
            Some(ceiling_int(ctx, &b)?)
        };
        (lo, hi)
    };
    Ok(Some(ng::PrimeRange::new(lo, hi)))
}

pub static RANDPRIME: Op = Op::function(
    "randprime",
    "sympy.ntheory.generate.randprime",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    randprime,
);

fn randprime(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (a.value(0), a.value(1));
    if ctx.host.compare(">=", &x, &y)? {
        return Ok(Value::None);
    }
    let (x, y) = (int_of(ctx, &x)?, int_of(ctx, &y)?);
    let n = ctx.host.randint(&(&x - 1), &y)?;
    let mut p = ng::nextprime(&n);
    if p >= y {
        p = ng::prevprime(&y).map_err(ve)?;
    }
    if p < x {
        return Err(super::value_error("no primes exist in the specified range"));
    }
    Ok(int_val(p))
}

pub static CYCLE_LENGTH: Op = Op::function(
    "cycle_length",
    "sympy.ntheory.generate.cycle_length",
    &[
        pos("f", Ty::Any),
        pos("x0", Ty::Any),
        opt("nmax", Ty::Any, Lit::None),
        opt("values", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |_, a| {
        let mut st = Cycle {
            f: a.value(0),
            x0: a.value(1),
            nmax: a.value(2),
            values: a.value(3),
            stage: Stage::Start,
        };
        Ok(lazy(move |ctx| st.next(ctx)))
    },
);

enum Stage {
    Start,
    /// The main loop; `resume`: a `yield hare` is pending its
    /// `hare = f(hare); lam += 1`.
    Loop {
        nmax: BigInt,
        values: bool,
        power: BigInt,
        lam: BigInt,
        i: BigInt,
        tortoise: Value,
        hare: Value,
        resume: bool,
    },
    Done,
}

struct Cycle {
    f: Value,
    x0: Value,
    nmax: Value,
    values: Value,
    stage: Stage,
}

impl Cycle {
    fn call(&self, ctx: &Ctx<'_>, x: &Value) -> Result<Value> {
        ctx.host.call(&self.f, vec![x.clone()])
    }

    fn next(&mut self, ctx: &Ctx<'_>) -> Result<Option<Value>> {
        if let Stage::Start = self.stage {
            // `nmax = int(nmax or 0)`
            let nmax = if ctx.truthy(&self.nmax)? {
                int_of(ctx, &self.nmax)?
            } else {
                BigInt::zero()
            };
            let hare = self.call(ctx, &self.x0)?;
            let values = ctx.truthy(&self.values)?;
            self.stage = Stage::Loop {
                nmax,
                values,
                power: BigInt::from(1),
                lam: BigInt::from(1),
                i: BigInt::from(1),
                tortoise: self.x0.clone(),
                hare,
                resume: false,
            };
            if values {
                return Ok(Some(self.x0.clone()));
            }
        }
        let Stage::Loop {
            nmax,
            values,
            power,
            lam,
            i,
            tortoise,
            hare,
            resume,
        } = std::mem::replace(&mut self.stage, Stage::Done)
        else {
            return Ok(None);
        };
        let (mut power, mut lam, mut i, mut tortoise, mut hare) = (power, lam, i, tortoise, hare);
        if resume {
            hare = self.call(ctx, &hare)?;
            lam += 1;
        }
        while !ctx.host.eq(&tortoise, &hare)? && (nmax.is_zero() || i < nmax) {
            i += 1;
            if power == lam {
                tortoise = hare.clone();
                power *= 2;
                lam = BigInt::zero();
            }
            if values {
                let y = hare.clone();
                self.stage = Stage::Loop {
                    nmax,
                    values,
                    power,
                    lam,
                    i,
                    tortoise,
                    hare,
                    resume: true,
                };
                return Ok(Some(y));
            }
            hare = self.call(ctx, &hare)?;
            lam += 1;
        }
        if !nmax.is_zero() && i == nmax {
            if values {
                return Ok(None);
            }
            return Ok(Some(Value::Tuple(vec![int_val(nmax), Value::None])));
        }
        if values {
            return Ok(None);
        }
        // The position of the first repetition of length `lam`.
        let mut mu = BigInt::zero();
        let mut tortoise = self.x0.clone();
        let mut hare = self.x0.clone();
        let steps = lam.to_u64().unwrap_or(u64::MAX);
        for _ in 0..steps {
            hare = self.call(ctx, &hare)?;
        }
        while !ctx.host.eq(&tortoise, &hare)? {
            tortoise = self.call(ctx, &tortoise)?;
            hare = self.call(ctx, &hare)?;
            mu += 1;
        }
        Ok(Some(Value::Tuple(vec![int_val(lam), int_val(mu)])))
    }
}

/// The deprecated `sympy.ntheory` wrappers of the functions moved to
/// `sympy.functions.combinatorial.numbers`: SymPy's deprecation warning,
/// then the function class applied to the arguments.
pub fn moved(ctx: &Ctx<'_>, old: &str, new: &str, f: Func, args: &[Value]) -> Result<Value> {
    ctx.host.deprecation_warning(
        &format!(
            "The `sympy.ntheory.{old}` has been moved to `sympy.functions.combinatorial.numbers.{new}`."
        ),
        "1.13",
        "deprecated-ntheory-symbolic-functions",
        2,
    )?;
    let args = args
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(ctx.core.func(f, &args)?))
}

macro_rules! moved_fn {
    ($($stat:ident $name:ident $module:literal $new:literal $f:ident ($($p:literal $(= $d:expr)?),*);)*) => {$(
        pub static $stat: Op = Op::function(
            stringify!($name),
            concat!("sympy.ntheory.", $module, ".", stringify!($name)),
            &[$(moved_fn!(@p $p $(= $d)?)),*],
            Ty::Any,
            |ctx, a| {
                let n = [$($p),*].len();
                let args: Vec<Value> = (0..n).map(|i| a.value(i)).collect();
                moved(ctx, concat!($module, ".", stringify!($name)), $new, Func::$f, &args)
            },
        );
    )*};
    (@p $p:literal) => { pos($p, Ty::Any) };
    (@p $p:literal = $d:expr) => { opt($p, Ty::Any, $d) };
}

moved_fn! {
    PRIMEPI primepi "generate" "primepi" Primepi("n");
    TOTIENT totient "factor_" "totient" Totient("n");
    REDUCED_TOTIENT reduced_totient "factor_" "reduced_totient" ReducedTotient("n");
    DIVISOR_SIGMA divisor_sigma "factor_" "divisor_sigma" DivisorSigma("n", "k" = Lit::Int(1));
    UDIVISOR_SIGMA udivisor_sigma "factor_" "udivisor_sigma" UdivisorSigma("n", "k" = Lit::Int(1));
    PRIMENU primenu "factor_" "primenu" Primenu("n");
    PRIMEOMEGA primeomega "factor_" "primeomega" Primeomega("n");
    LEGENDRE_SYMBOL legendre_symbol "residue_ntheory" "legendre_symbol" LegendreSymbol("a", "p");
    JACOBI_SYMBOL jacobi_symbol "residue_ntheory" "jacobi_symbol" JacobiSymbol("m", "n");
    MOBIUS mobius "residue_ntheory" "mobius" Mobius("n");
}

/// `npartitions(n, verbose=False)`: `partition(n)` (`verbose` unused).
pub static NPARTITIONS: Op = Op::function(
    "npartitions",
    "sympy.ntheory.partitions_.npartitions",
    &[pos("n", Ty::Any), opt("verbose", Ty::Any, Lit::Bool(false))],
    Ty::Any,
    |ctx, a| {
        moved(
            ctx,
            "partitions_.npartitions",
            "partition",
            Func::Partition,
            &[a.value(0)],
        )
    },
);
