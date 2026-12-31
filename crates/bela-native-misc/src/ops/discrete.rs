//! `sympy.discrete`: the transforms, convolutions and linear recurrences
//! of discrete sequences. The algorithms are `bela_series::discrete`; the
//! kernels here are SymPy's argument handling around them.
use bela_series::prelude::DiscreteConvolutionsContext as _;
use bela_series::prelude::DiscreteRecurrencesContext as _;
use bela_series::prelude::DiscreteTransformsContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Expr, Integer, Number};
use bela_series::discrete::convolutions;
use bela_series::discrete::transforms;

use crate::bind::Args;
use crate::context::Ctx;
use crate::context::readers::{exact_int, int_like, int_val, ints, list, type_error, value_error};
use crate::error::Result;
use crate::integer_input::as_int;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

fn exprs_out(v: Vec<Expr>) -> Value {
    Value::List(v.into_iter().map(Value::Expr).collect())
}

/// `[sympify(arg) for arg in seq]`.
fn sympified(ctx: &Ctx<'_>, seq: &Value) -> Result<Vec<Expr>> {
    list(ctx, seq)?
        .iter()
        .map(|x| ctx.sympify_expr(x))
        .collect()
}

/// The same after SymPy's `iterable(seq)` check, whose failure names
/// `what`.
fn sequence(ctx: &Ctx<'_>, seq: &Value, what: &str) -> Result<Vec<Expr>> {
    if !ctx.host.iterable(seq)? {
        return Err(type_error(format!("Expected a sequence of {what}")));
    }
    sympified(ctx, seq)
}

/// `[as_int(x) for x in seq]`.
fn as_ints(ctx: &Ctx<'_>, seq: &Value) -> Result<Vec<BigInt>> {
    list(ctx, seq)?.iter().map(|x| as_int(ctx, x)).collect()
}

fn dps_of(ctx: &Ctx<'_>, v: &Value) -> Result<Option<i64>> {
    match v {
        Value::None => Ok(None),
        v => ctx.index(v, "dps").map(Some),
    }
}

fn fourier(ctx: &Ctx<'_>, a: &Args, inverse: bool) -> Result<Value> {
    let seq = sequence(
        ctx,
        &a.value(0),
        "numeric coefficients for Fourier Transform",
    )?;
    let dps = dps_of(ctx, &a.value(1))?;
    let core = ctx.core;
    Ok(exprs_out(
        ctx.detached(|| core.fourier_transform(&seq, dps, inverse))?,
    ))
}

const SEQ_DPS: &[crate::op::Param] = &[pos("seq", Ty::Any), opt("dps", Ty::Any, Lit::None)];

pub static FFT: Op = Op::function(
    "fft",
    "sympy.discrete.transforms.fft",
    SEQ_DPS,
    Ty::Any,
    |ctx, a| fourier(ctx, a, false),
);

pub static IFFT: Op = Op::function(
    "ifft",
    "sympy.discrete.transforms.ifft",
    SEQ_DPS,
    Ty::Any,
    |ctx, a| fourier(ctx, a, true),
);

fn number_theoretic(ctx: &Ctx<'_>, a: &Args, inverse: bool) -> Result<Value> {
    let (seq, prime) = (a.value(0), a.value(1));
    if !ctx.host.iterable(&seq)? {
        return Err(type_error(
            "Expected a sequence of integer coefficients for Number Theoretic Transform",
        ));
    }
    let p = as_int(ctx, &prime)?;
    let xs = as_ints(ctx, &seq)?;
    Ok(ints(transforms::number_theoretic_transform(
        &xs, &p, inverse,
    )?))
}

const SEQ_PRIME: &[crate::op::Param] = &[pos("seq", Ty::Any), pos("prime", Ty::Any)];

pub static NTT: Op = Op::function(
    "ntt",
    "sympy.discrete.transforms.ntt",
    SEQ_PRIME,
    Ty::Any,
    |ctx, a| number_theoretic(ctx, a, false),
);

pub static INTT: Op = Op::function(
    "intt",
    "sympy.discrete.transforms.intt",
    SEQ_PRIME,
    Ty::Any,
    |ctx, a| number_theoretic(ctx, a, true),
);

fn walsh_hadamard(ctx: &Ctx<'_>, a: &Args, inverse: bool) -> Result<Value> {
    let seq = sequence(
        ctx,
        &a.value(0),
        "coefficients for Walsh Hadamard Transform",
    )?;
    Ok(exprs_out(ctx.core.walsh_hadamard_transform(&seq, inverse)))
}

pub static FWHT: Op = Op::function(
    "fwht",
    "sympy.discrete.transforms.fwht",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |ctx, a| walsh_hadamard(ctx, a, false),
);

pub static IFWHT: Op = Op::function(
    "ifwht",
    "sympy.discrete.transforms.ifwht",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |ctx, a| walsh_hadamard(ctx, a, true),
);

fn mobius(ctx: &Ctx<'_>, a: &Args, sgn: i64) -> Result<Value> {
    let seq = sequence(ctx, &a.value(0), "coefficients")?;
    let subset = ctx.truthy(&a.value(1))?;
    Ok(exprs_out(ctx.core.mobius_transform(&seq, sgn, subset)))
}

const SEQ_SUBSET: &[crate::op::Param] =
    &[pos("seq", Ty::Any), opt("subset", Ty::Any, Lit::Bool(true))];

pub static MOBIUS_TRANSFORM: Op = Op::function(
    "mobius_transform",
    "sympy.discrete.transforms.mobius_transform",
    SEQ_SUBSET,
    Ty::Any,
    |ctx, a| mobius(ctx, a, 1),
);

pub static INVERSE_MOBIUS_TRANSFORM: Op = Op::function(
    "inverse_mobius_transform",
    "sympy.discrete.transforms.inverse_mobius_transform",
    SEQ_SUBSET,
    Ty::Any,
    |ctx, a| mobius(ctx, a, -1),
);

// ---- convolutions ---------------------------------------------------

fn conv_fft(ctx: &Ctx<'_>, a: &Value, b: &Value, dps: &Value) -> Result<Vec<Value>> {
    let (x, y) = (sympified(ctx, a)?, sympified(ctx, b)?);
    let dps = dps_of(ctx, dps)?;
    let core = ctx.core;
    let out = ctx.detached(|| core.convolution_fft(&x, &y, dps))?;
    Ok(out.into_iter().map(Value::Expr).collect())
}

fn conv_ntt(ctx: &Ctx<'_>, a: &Value, b: &Value, prime: &Value) -> Result<Vec<BigInt>> {
    let (x, y) = (as_ints(ctx, a)?, as_ints(ctx, b)?);
    let p = as_int(ctx, prime)?;
    Ok(convolutions::convolution_ntt(&x, &y, &p)?)
}

fn conv_fwht(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<Vec<Value>> {
    let (x, y) = (sympified(ctx, a)?, sympified(ctx, b)?);
    let out = ctx.core.convolution_fwht(&x, &y);
    Ok(out.into_iter().map(Value::Expr).collect())
}

fn conv_subset(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<Vec<Value>> {
    if !ctx.truthy(a)? || !ctx.truthy(b)? {
        return Ok(vec![]);
    }
    if !ctx.host.iterable(a)? || !ctx.host.iterable(b)? {
        return Err(type_error(
            "Expected a sequence of coefficients for convolution",
        ));
    }
    let (x, y) = (sympified(ctx, a)?, sympified(ctx, b)?);
    let out = ctx.core.convolution_subset(&x, &y);
    Ok(out.into_iter().map(Value::Expr).collect())
}

/// `max(abs(c) for c in a)` of `convolution_int`: its error on an empty
/// sequence, and the integer items.
fn conv_int_items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<BigInt>> {
    let items = list(ctx, v)?;
    if items.is_empty() {
        return Err(value_error("max() iterable argument is empty"));
    }
    items
        .iter()
        .map(|x| match exact_int(x) {
            Some(i) => Ok(i),
            None => Ok(ctx.host.int(x)?.to_big()),
        })
        .collect()
}

/// The exact-rational reading of a sequence of `convolution`: the
/// numerators over one common denominator, or None when an item is not
/// an `int`, `Integer` or `Rational`.
fn rational_items(items: &[Value]) -> Option<(Vec<BigInt>, BigInt)> {
    let mut parts = Vec::with_capacity(items.len());
    let mut den = BigInt::one();
    for x in items {
        let (p, q) = match x {
            Value::Int(i) => (i.to_big(), BigInt::one()),
            Value::Bool(b) => (BigInt::from(u8::from(*b)), BigInt::one()),
            Value::Expr(e) => match e.as_number() {
                Some(Number::Integer(i)) => (i.to_big(), BigInt::one()),
                Some(Number::Rational(r)) => (r.numer().to_big(), r.denom().to_big()),
                _ => return None,
            },
            _ => return None,
        };
        den = den.lcm(&q);
        parts.push((p, q));
    }
    let nums = parts.into_iter().map(|(p, q)| p * (&den / q)).collect();
    Some((nums, den))
}

/// `[sum(ls[i::c]) for i in range(c)]`.
fn cyclic(ctx: &Ctx<'_>, ls: Vec<Value>, c: usize) -> Result<Vec<Value>> {
    (0..c)
        .map(|i| {
            let part: Vec<Value> = ls.iter().skip(i).step_by(c).cloned().collect();
            if part.is_empty() {
                return Ok(Value::int(0));
            }
            if part.iter().all(|v| matches!(v, Value::Int(_))) {
                let mut s = BigInt::zero();
                for v in &part {
                    if let Value::Int(n) = v {
                        s += n.to_big();
                    }
                }
                return Ok(int_val(s));
            }
            ctx.host.add(ctx.core, part)
        })
        .collect()
}

fn convolution(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (a.value(0), a.value(1));
    let c = as_int(ctx, &a.value(2))?;
    if c.is_negative() {
        return Err(value_error(
            "The length for cyclic convolution must be non-negative",
        ));
    }
    let c = c
        .to_usize()
        .ok_or_else(|| value_error("cyclic convolution length is too large"))?;
    let (dps, prime) = (a.value(3), a.value(4));
    let dyadic = ctx.truthy(&a.value(5))?;
    let subset = ctx.truthy(&a.value(6))?;
    let chosen = usize::from(!matches!(prime, Value::None))
        + usize::from(!matches!(dps, Value::None))
        + usize::from(dyadic)
        + usize::from(subset);
    if chosen > 1 {
        return Err(type_error(
            "Ambiguity in determining the type of convolution",
        ));
    }
    if !matches!(prime, Value::None) {
        let ls = conv_ntt(ctx, &x, &y, &prime)?;
        if c == 0 {
            return Ok(ints(ls));
        }
        let p = as_int(ctx, &prime)?;
        let out = (0..c)
            .map(|i| {
                let s: BigInt = ls.iter().skip(i).step_by(c).sum();
                int_like(ctx, s.mod_floor(&p), &[&prime])
            })
            .collect();
        return Ok(Value::List(out));
    }
    let ls = if dyadic {
        conv_fwht(ctx, &x, &y)?
    } else if subset {
        conv_subset(ctx, &x, &y)?
    } else {
        let (xs, ys) = (list(ctx, &x)?, list(ctx, &y)?);
        match (rational_items(&xs), rational_items(&ys)) {
            (Some((ia, ma)), Some((ib, mb))) => {
                if ia.is_empty() || ib.is_empty() {
                    return Err(value_error("max() iterable argument is empty"));
                }
                let den = ma * mb;
                let mut ls = convolutions::convolution_int(&ia, &ib);
                // The packed integer product trims leading zero
                // coefficients; a convolution is a sequence and keeps
                // its length.
                ls.resize((ia.len() + ib.len() - 1).max(ls.len()), BigInt::zero());
                if den.is_one() {
                    ls.into_iter().map(int_val).collect()
                } else {
                    let den = Integer::from_big(den);
                    ls.into_iter()
                        .map(|n| {
                            Ok(Value::Expr(
                                ctx.core.rational(Integer::from_big(n), den.clone())?,
                            ))
                        })
                        .collect::<Result<Vec<_>>>()?
                }
            }
            _ => conv_fft(ctx, &Value::List(xs), &Value::List(ys), &dps)?,
        }
    };
    if c == 0 {
        return Ok(Value::List(ls));
    }
    Ok(Value::List(cyclic(ctx, ls, c)?))
}

pub static CONVOLUTION: Op = Op::function(
    "convolution",
    "sympy.discrete.convolutions.convolution",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        opt("cycle", Ty::Any, Lit::Int(0)),
        opt("dps", Ty::Any, Lit::None),
        opt("prime", Ty::Any, Lit::None),
        opt("dyadic", Ty::Any, Lit::None),
        opt("subset", Ty::Any, Lit::None),
    ],
    Ty::Any,
    convolution,
);

const A_B: &[crate::op::Param] = &[pos("a", Ty::Any), pos("b", Ty::Any)];

pub static CONVOLUTION_FFT: Op = Op::function(
    "convolution_fft",
    "sympy.discrete.convolutions.convolution_fft",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        opt("dps", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        Ok(Value::List(conv_fft(
            ctx,
            &a.value(0),
            &a.value(1),
            &a.value(2),
        )?))
    },
);

pub static CONVOLUTION_NTT: Op = Op::function(
    "convolution_ntt",
    "sympy.discrete.convolutions.convolution_ntt",
    &[pos("a", Ty::Any), pos("b", Ty::Any), pos("prime", Ty::Any)],
    Ty::Any,
    |ctx, a| Ok(ints(conv_ntt(ctx, &a.value(0), &a.value(1), &a.value(2))?)),
);

pub static CONVOLUTION_FWHT: Op = Op::function(
    "convolution_fwht",
    "sympy.discrete.convolutions.convolution_fwht",
    A_B,
    Ty::Any,
    |ctx, a| Ok(Value::List(conv_fwht(ctx, &a.value(0), &a.value(1))?)),
);

pub static CONVOLUTION_SUBSET: Op = Op::function(
    "convolution_subset",
    "sympy.discrete.convolutions.convolution_subset",
    A_B,
    Ty::Any,
    |ctx, a| Ok(Value::List(conv_subset(ctx, &a.value(0), &a.value(1))?)),
);

fn product(ctx: &Ctx<'_>, a: &Args, subset: bool) -> Result<Value> {
    // `if not a or not b: return []` comes first (so `0` is no sequence
    // error).
    if !ctx.truthy(&a.value(0))? || !ctx.truthy(&a.value(1))? {
        return Ok(Value::List(vec![]));
    }
    for v in [a.value(0), a.value(1)] {
        if !ctx.host.iterable(&v)? {
            return Err(type_error(format!(
                "'{}' object is not subscriptable",
                ctx.host.type_name(&v)
            )));
        }
    }
    let (x, y) = (sympified(ctx, &a.value(0))?, sympified(ctx, &a.value(1))?);
    Ok(exprs_out(ctx.core.mobius_product(&x, &y, subset)))
}

pub static COVERING_PRODUCT: Op = Op::function(
    "covering_product",
    "sympy.discrete.convolutions.covering_product",
    A_B,
    Ty::Any,
    |ctx, a| product(ctx, a, true),
);

pub static INTERSECTING_PRODUCT: Op = Op::function(
    "intersecting_product",
    "sympy.discrete.convolutions.intersecting_product",
    A_B,
    Ty::Any,
    |ctx, a| product(ctx, a, false),
);

pub static CONVOLUTION_INT: Op = Op::function(
    "convolution_int",
    "sympy.discrete.convolutions.convolution_int",
    A_B,
    Ty::Any,
    |ctx, a| {
        let x = conv_int_items(ctx, &a.value(0))?;
        let y = conv_int_items(ctx, &a.value(1))?;
        Ok(ints(convolutions::convolution_int(&x, &y)))
    },
);

// ---- recurrences ----------------------------------------------------

fn linrec(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (coeffs, init) = (a.value(0), a.value(1));
    if !ctx.truthy(&coeffs)? {
        return Ok(Value::Expr(ctx.core.zero()));
    }
    if !ctx.host.iterable(&coeffs)? {
        return Err(type_error(
            "Expected a sequence of coefficients for the recurrence",
        ));
    }
    if !ctx.host.iterable(&init)? {
        return Err(type_error(
            "Expected a sequence of values for the initialization of the recurrence",
        ));
    }
    let n = as_int(ctx, &a.value(2))?;
    if n.is_negative() {
        return Err(value_error(
            "Point of evaluation of recurrence must be a non-negative integer",
        ));
    }
    let n = n
        .to_usize()
        .ok_or_else(|| value_error("point of evaluation is too large"))?;
    let c = sympified(ctx, &coeffs)?;
    let mut b = sympified(ctx, &init)?;
    if b.len() > c.len() {
        return Err(type_error(
            "Count of initial values should not exceed the order of the recurrence",
        ));
    }
    b.resize(c.len(), ctx.core.zero());
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached_value(|| core.linrec(&c, &b, n))?))
}

pub static LINREC: Op = Op::function(
    "linrec",
    "sympy.discrete.recurrences.linrec",
    &[
        pos("coeffs", Ty::Any),
        pos("init", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    linrec,
);

pub static LINREC_COEFFS: Op = Op::function(
    "linrec_coeffs",
    "sympy.discrete.recurrences.linrec_coeffs",
    &[pos("c", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let c = sympified(ctx, &a.value(0))?;
        let n = ctx.index(&a.value(1), "n")?;
        if n < 0 {
            // `[S.Zero]*n + [S.One] + [S.Zero]*(k - n - 1)`: a list times a
            // negative count is empty.
            let zeros = (c.len() as i64)
                .checked_sub(n + 1)
                .and_then(|z| usize::try_from(z).ok())
                .filter(|&z| z <= 1 << 28)
                .ok_or_else(|| {
                    crate::error::NativeError::Core(bela_core::Error::Overflow(
                        "cannot fit 'int' into an index-sized integer".into(),
                    ))
                })?;
            let mut out = vec![ctx.core.one()];
            out.extend(std::iter::repeat_n(ctx.core.zero(), zeros));
            return Ok(exprs_out(out));
        }
        let n = usize::try_from(n).map_err(|_| {
            crate::error::NativeError::Core(bela_core::Error::Overflow(
                "can't convert negative int to unsigned".into(),
            ))
        })?;
        Ok(exprs_out(ctx.core.linrec_coeffs(&c, n)))
    },
);
