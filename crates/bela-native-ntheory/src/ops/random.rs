//! Private stream primitives used by public shared random-dependent kernels.
use crate::op::{Lit, Ty, kwonly, opt, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use bela_core::Error;
use bela_ntheory::rng::range_length;

const SOURCE: crate::Param = pos("source", Ty::Any);
fn source<'a>(
    ctx: &'a Ctx<'_>,
    a: &Args,
) -> Result<bela_native_ntheory_support::primitive_source::TypedSource<'a>> {
    let v = a.value(0);
    ctx.host
        .random_source(if v.is_none() {
            &Value::Builtin("_stdlib_random")
        } else {
            &v
        })
        .map(bela_native_ntheory_support::primitive_source::typed)
}
fn invalid(message: &str) -> NativeError {
    Error::InvalidArgument(message.into()).into()
}

pub static NEW: Op = Op::function(
    "_random_new",
    "sympy_bela._runtime._random_new",
    &[opt("seed", Ty::Any, Lit::None)],
    Ty::Any,
    new,
)
.borrow_objects();
fn new(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    ctx.host.random_new(&a.value(0))
}
pub static DRAW: Op = Op::function(
    "_random_draw",
    "sympy_bela._runtime._random_draw",
    &[SOURCE],
    Ty::Any,
    draw,
);
fn draw(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Float(source(ctx, a)?.draw()?))
}
pub static BITS: Op = Op::function(
    "_random_bits",
    "sympy_bela._runtime._random_bits",
    &[SOURCE, pos("k", Ty::Int)],
    Ty::Any,
    bits,
);
fn bits(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = ctx.host.index_integer(&a.value(1))?.to_big();
    if k < BigInt::zero() {
        return Err(invalid(if ctx.host.cpython_minor() >= 14 {
            "Cannot convert negative int"
        } else {
            "number of bits must be non-negative"
        }));
    }
    if ctx.host.cpython_minor() < 14 && k > BigInt::from(i32::MAX) {
        return Err(Error::Overflow("Python int too large to convert to C int".into()).into());
    }
    let k = k
        .to_u64()
        .ok_or_else(|| Error::Overflow("Python int too large for C uint64_t".into()))?;
    Ok(Value::Int(source(ctx, a)?.bits(k)?.into()))
}
macro_rules! distribution {
    ($op:ident,$name:literal,$method:ident,$a:literal,$b:literal,$da:expr,$db:expr) => {
        pub static $op: Op = Op::function(
            concat!("_random_", $name),
            concat!("sympy_bela._runtime._random_", $name),
            &[
                SOURCE,
                opt($a, Ty::Any, Lit::Float($da)),
                opt($b, Ty::Any, Lit::Float($db)),
            ],
            Ty::Any,
            $method,
        );
        fn $method(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
            let x = ctx.host.float(&a.value(1))?;
            let y = ctx.host.float(&a.value(2))?;
            Ok(Value::Float(source(ctx, a)?.$method(x, y)?))
        }
    };
}
distribution!(UNIFORM, "uniform", uniform, "a", "b", 0.0, 1.0);
distribution!(GAUSS, "gauss", gauss, "mu", "sigma", 0.0, 1.0);
distribution!(
    NORMAL,
    "normalvariate",
    normalvariate,
    "mu",
    "sigma",
    0.0,
    1.0
);

pub static RANGE: Op = Op::function(
    "_random_range",
    "sympy_bela._runtime._random_range",
    &[
        SOURCE,
        pos("start", Ty::Int),
        opt("stop", Ty::Any, Lit::None),
        opt("step", Ty::Int, Lit::Int(1)),
    ],
    Ty::Any,
    range,
);
fn range(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut start = ctx.host.index_integer(&a.value(1))?.to_big();
    if a.value(2).is_none() && !matches!(a.value(3), Value::Int(n) if n.to_i64() == Some(1)) {
        return Err(crate::random::type_error(
            "Missing a non-None stop argument",
        ));
    }
    let step = ctx.host.index_integer(&a.value(3))?.to_big();
    let stop = if a.value(2).is_none() {
        if start <= BigInt::zero() {
            return Err(invalid("empty range for randrange()"));
        }
        let stop = start;
        start = BigInt::zero();
        stop
    } else {
        ctx.host.index_integer(&a.value(2))?.to_big()
    };
    let n = range_length(&start, &stop, &step).map_err(|message| {
        if ctx.host.cpython_minor() == 11 && step == BigInt::from(1) {
            return invalid(
                &bela_native_ntheory_support::random_defaults::empty_randint(
                    11,
                    &start,
                    &(&stop - 1),
                ),
            );
        }
        Error::InvalidArgument(message).into()
    })?;
    Ok(Value::Int(
        (start + step * source(ctx, a)?.below(&n)?).into(),
    ))
}

pub static SAMPLE: Op = Op::function(
    "_random_sample",
    "sympy_bela._runtime._random_sample",
    &[
        SOURCE,
        pos("population", Ty::Any),
        pos("k", Ty::Int),
        kwonly("counts", Ty::Any, Lit::None),
    ],
    Ty::Any,
    sample,
);
fn sample(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(1);
    if !ctx.host.sequence_abc(&p)? {
        return Err(crate::random::type_error(
            "Population must be a sequence.  For dicts or sets, use sorted(d).",
        ));
    }
    let k = ctx.host.index_integer(&a.value(2))?.to_big();
    let mut n = ctx.host.sequence_len(&p)?;
    let counts = if a.value(3).is_none() {
        None
    } else {
        let v = a.value(3);
        let counts = match &v {
            Value::List(c) | Value::Tuple(c) => c.clone(),
            _ => ctx
                .host
                .iter_items(&v, false)?
                .ok_or_else(|| crate::random::type_error("counts is not iterable"))?,
        };
        if counts.len() != n {
            return Err(invalid(
                "The number of counts does not match the population",
            ));
        }
        let mut sum = BigInt::zero();
        let mut cumulative = Vec::with_capacity(n);
        for c in &counts {
            sum += match c {
                Value::Int(i) => i.to_big(),
                Value::Bool(b) => BigInt::from(u8::from(*b)),
                _ => return Err(crate::random::type_error("Counts must be integers")),
            };
            cumulative.push(sum.clone());
        }
        if ctx.host.cpython_minor() == 11 && sum <= BigInt::zero() {
            return Err(invalid("Total of counts must be greater than zero"));
        }
        if sum < BigInt::zero() {
            return Err(invalid("Counts must be non-negative"));
        }
        n = sum.to_usize().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
        cumulative.pop();
        Some(cumulative)
    };
    let k = k
        .to_usize()
        .filter(|k| *k <= n)
        .ok_or_else(|| invalid("Sample larger than population or is negative"))?;
    let indices = source(ctx, a)?.sample_indices(n, k)?;
    Ok(Value::List(
        indices
            .into_iter()
            .map(|i| {
                let j = match &counts {
                    None => i,
                    Some(cs) => cs.partition_point(|c| *c <= BigInt::from(i)),
                };
                ctx.host.sequence_item(&p, j)
            })
            .collect::<Result<Vec<_>>>()?,
    ))
}
pub static CHOICE: Op = Op::function(
    "_random_choice",
    "sympy_bela._runtime._random_choice",
    &[SOURCE, pos("seq", Ty::Any)],
    Ty::Any,
    choice,
);
fn choice(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(1);
    let n = ctx.host.sequence_len(&p)?;
    if n == 0 {
        return Err(Error::Index("Cannot choose from an empty sequence".into()).into());
    }
    let i = source(ctx, a)?
        .below(&n.into())?
        .to_usize()
        .expect("bounded index");
    ctx.host.sequence_item(&p, i)
}
pub static SHUFFLED: Op = Op::function(
    "_random_shuffled",
    "sympy_bela._runtime._random_shuffled",
    &[SOURCE, pos("seq", Ty::Any)],
    Ty::Any,
    shuffled,
);
fn shuffled(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(1);
    let mut indices: Vec<usize> = (0..ctx.host.sequence_len(&p)?).collect();
    source(ctx, a)?.shuffle_indices(&mut indices)?;
    Ok(Value::List(
        indices
            .into_iter()
            .map(|i| ctx.host.sequence_item(&p, i))
            .collect::<Result<Vec<_>>>()?,
    ))
}

pub static SEED: Op = Op::function(
    "_random_seed",
    "sympy_bela._runtime._random_seed",
    &[
        opt("source", Ty::Any, Lit::None),
        opt("seed", Ty::Any, Lit::None),
        kwonly("stream", Ty::Str, Lit::Str("stdlib")),
    ],
    Ty::Any,
    seed,
)
.borrow_objects();
fn seed(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut target = a.value(0);
    if target.is_none() || ctx.host.same_object(&target, &Value::None) {
        target = match ctx.host.to_str(&a.value(2))?.as_str() {
            "stdlib" => Value::Builtin("_stdlib_random"),
            "sympy" => Value::Builtin("_sympy_random"),
            _ => return Err(invalid("unknown random stream")),
        };
    }
    let Value::Random(fresh) = ctx.host.random_new(&a.value(1))? else {
        unreachable!("random_new returns a stream")
    };
    let state = fresh.lock().unwrap_or_else(|e| e.into_inner()).clone();
    ctx.host.random_set_state(&target, &state)?;
    Ok(Value::None)
}
