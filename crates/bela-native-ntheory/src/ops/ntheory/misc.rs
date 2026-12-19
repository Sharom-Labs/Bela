//! `sympy.ntheory`'s digit, Egyptian fraction, binomial table, Chinese
//! remainder and `nthroot_mod` functions over `bela_ntheory`, with
//! SymPy's argument readings.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Error, Integer, Number};
use bela_ntheory::egyptian as eg;
use bela_ntheory::modular as md;
use bela_ntheory::multinomial as mn;

use super::{as_int, int_val, ints, value_error, ve};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

/// `digits(n, b)` as SymPy builds it: `[b, d0, d1, ...]` (`-b` first for a
/// negative `n`).
fn digit_list(ctx: &Ctx<'_>, n: &Value, b: &Value) -> Result<(BigInt, Vec<BigInt>)> {
    let b = as_int(ctx, b)?;
    let n = as_int(ctx, n)?;
    if b < BigInt::from(2) {
        return Err(value_error("b must be greater than 1"));
    }
    let y = bela_ntheory::digits(&n, &b);
    Ok((n, y))
}

pub static DIGITS: Op = Op::function(
    "digits",
    "sympy.ntheory.digits.digits",
    &[
        pos("n", Ty::Any),
        opt("b", Ty::Any, Lit::Int(10)),
        opt("digits", Ty::Any, Lit::None),
    ],
    Ty::Any,
    digits,
);

fn digits(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (n, mut y) = digit_list(ctx, &a.value(0), &a.value(1))?;
    let want = a.value(2);
    if !want.is_none() {
        let ndig = BigInt::from(y.len() - 1);
        let want = as_int(ctx, &want)?;
        if ndig > want {
            return Err(value_error(format!(
                "For {n}, at least {ndig} digits are needed."
            )));
        }
        if ndig < want {
            let pad = (want - ndig).to_usize().unwrap_or(0);
            y.splice(1..1, std::iter::repeat_n(BigInt::zero(), pad));
        }
    }
    Ok(ints(y))
}

pub static IS_PALINDROMIC: Op = Op::function(
    "is_palindromic",
    "sympy.ntheory.digits.is_palindromic",
    &[pos("n", Ty::Any), opt("b", Ty::Any, Lit::Int(10))],
    Ty::Any,
    |ctx, a| {
        let (_, y) = digit_list(ctx, &a.value(0), &a.value(1))?;
        let d = &y[1..];
        Ok(Value::Bool(d.iter().eq(d.iter().rev())))
    },
);

fn integer(ctx: &Ctx<'_>, n: BigInt) -> Value {
    Value::Expr(ctx.core.integer(Integer::from_big(n)))
}

pub static EGYPTIAN_FRACTION: Op = Op::function(
    "egyptian_fraction",
    "sympy.ntheory.egyptian_fraction.egyptian_fraction",
    &[
        pos("r", Ty::Any),
        opt("algorithm", Ty::Any, Lit::Str("Greedy")),
    ],
    Ty::Any,
    egyptian_fraction,
);

/// A SymPy `Rational` (an `Integer` included) as `(p, q)`.
pub fn rational_of(v: &Value) -> Option<(BigInt, BigInt)> {
    match v {
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Some((i.to_big(), BigInt::one())),
            Some(Number::Rational(r)) => Some((r.numer().to_big(), r.denom().to_big())),
            _ => None,
        },
        _ => None,
    }
}

fn egyptian_fraction(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = a.value(0);
    let (x, y) = match rational_of(&r) {
        Some(pq) => pq,
        None => {
            // `Rational(*r)` of a 2-tuple (`tuple` or SymPy's `Tuple`).
            let items = match &r {
                Value::Tuple(xs) => Some(xs.clone()),
                Value::Expr(e)
                    if matches!(
                        e.node(),
                        bela_core::Node::Compound(bela_core::Compound::Tuple, _)
                    ) =>
                {
                    Some(
                        e.args()
                            .iter()
                            .cloned()
                            .map(Value::Expr)
                            .collect::<Vec<_>>(),
                    )
                }
                _ => None,
            };
            let Some(items) = items.filter(|xs| xs.len() == 2) else {
                return Err(value_error("Value must be a Rational or tuple of ints"));
            };
            let p = ctx.sympify_expr(&items[0])?;
            let q = ctx.sympify_expr(&items[1])?;
            let v = ctx.core.div(&p, &q)?;
            rational_of(&Value::Expr(v.clone())).ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "invalid input: {}",
                    ctx.host.to_str(&items[0]).unwrap_or_default()
                )))
            })?
        }
    };
    if !x.is_positive() {
        return Err(value_error("Value must be positive"));
    }
    if y.is_one() && x == BigInt::from(2) {
        return Ok(Value::List(
            [1, 2, 3, 6]
                .into_iter()
                .map(|i| integer(ctx, BigInt::from(i)))
                .collect(),
        ));
    }
    if x == &y + 1 {
        return Ok(Value::List(vec![
            integer(ctx, BigInt::one()),
            integer(ctx, y),
        ]));
    }
    let (prefix, (rp, rq)) = eg::harmonic(&x, &y);
    let mut out: Vec<Value> = prefix.into_iter().map(|d| integer(ctx, d)).collect();
    if rp.is_zero() {
        return Ok(Value::List(out));
    }
    let alloc = |_| NativeError::Core(Error::Memory);
    let algorithm = ctx.string_value(&a.value(1));
    let post = match algorithm.as_deref() {
        Some("Greedy") => eg::greedy(&rp, &rq),
        Some("Graham Jewett") => eg::graham_jewett(&rp, &rq).map_err(alloc)?,
        Some("Takenouchi") => eg::takenouchi(&rp, &rq).map_err(alloc)?,
        Some("Golomb") => eg::golomb(&rp, &rq),
        _ => return Err(value_error("Entered invalid algorithm")),
    };
    out.extend(post.into_iter().map(|d| integer(ctx, d)));
    Ok(Value::List(out))
}

/// A table size `n` the engine takes as a machine word.
fn word(n: &BigInt) -> Result<u64> {
    n.to_u64().ok_or_else(|| {
        NativeError::Core(Error::Overflow(if n.is_negative() {
            "can't convert negative int to unsigned".into()
        } else {
            "int too big to convert".into()
        }))
    })
}

pub static BINOMIAL_COEFFICIENTS: Op = Op::function(
    "binomial_coefficients",
    "sympy.ntheory.multinomial.binomial_coefficients",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        if n.is_negative() {
            // `{(0, n): 1, (n, 0): 1}` and no loop.
            let pair = |a: BigInt, b: BigInt| Value::Tuple(vec![int_val(a), int_val(b)]);
            return Ok(Value::Dict(vec![
                (pair(BigInt::zero(), n.clone()), Value::int(1)),
                (pair(n, BigInt::zero()), Value::int(1)),
            ]));
        }
        let t = mn::binomial_coefficients(word(&n)?);
        Ok(Value::Dict(
            t.into_iter()
                .map(|((i, j), c)| {
                    (
                        Value::Tuple(vec![Value::int(i as i64), Value::int(j as i64)]),
                        int_val(c),
                    )
                })
                .collect(),
        ))
    },
);

pub static BINOMIAL_COEFFICIENTS_LIST: Op = Op::function(
    "binomial_coefficients_list",
    "sympy.ntheory.multinomial.binomial_coefficients_list",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        if n.is_negative() {
            // `[1] * (n + 1)`
            return Ok(Value::List(vec![]));
        }
        Ok(ints(mn::binomial_coefficients_list(word(&n)?)))
    },
);

pub static MULTINOMIAL_COEFFICIENTS: Op = Op::function(
    "multinomial_coefficients",
    "sympy.ntheory.multinomial.multinomial_coefficients",
    &[pos("m", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let m = as_int(ctx, &a.value(0))?;
        let n = as_int(ctx, &a.value(1))?;
        // Neither of these shortcuts needs a machine-sized degree.
        if m.is_zero() {
            return Ok(Value::Dict(if n.is_zero() {
                vec![(Value::Tuple(vec![]), Value::int(1))]
            } else {
                vec![]
            }));
        }
        // A negative m: `t = [n] + [0]*(m - 1)` is `[n]` and the co-lex
        // loop doesn't run, `{(n,): 1}`.
        if m.is_negative() {
            return Ok(Value::Dict(vec![(
                Value::Tuple(vec![int_val(n)]),
                Value::int(1),
            )]));
        }
        let t = mn::multinomial_coefficients(word(&m)? as usize, word(&n)?);
        Ok(Value::Dict(
            t.into_iter()
                .map(|(k, c)| {
                    (
                        Value::Tuple(k.into_iter().map(|i| Value::int(i as i64)).collect()),
                        int_val(c),
                    )
                })
                .collect(),
        ))
    },
);

/// The items of an iterable argument (`list(map(as_int, m))`).
fn int_items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<BigInt>> {
    let items = match v {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        })?,
    };
    items.iter().map(|x| as_int(ctx, x)).collect()
}

fn pair(a: BigInt, b: BigInt) -> Value {
    Value::Tuple(vec![int_val(a), int_val(b)])
}

fn zero_modulus() -> NativeError {
    NativeError::Core(Error::ZeroDivision(
        "integer division or modulo by zero".into(),
    ))
}

pub static CRT: Op = Op::function(
    "crt",
    "sympy.ntheory.modular.crt",
    &[
        pos("m", Ty::Any),
        pos("v", Ty::Any),
        opt("symmetric", Ty::Any, Lit::Bool(false)),
        opt("check", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    crt,
);

fn crt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = int_items(ctx, &a.value(0))?;
    let v = int_items(ctx, &a.value(1))?;
    let symmetric = ctx.truthy(&a.value(2))?;
    // `gf_crt` first divides the product by each modulus.
    if m.iter().any(Zero::is_zero) {
        return Err(zero_modulus());
    }
    let r = if ctx.truthy(&a.value(3))? {
        md::crt(&m, &v)
    } else {
        Some((md::gf_crt(&v, &m), m.iter().product()))
    };
    let Some((x, mm)) = r else {
        return Ok(Value::None);
    };
    if symmetric {
        return Ok(pair(md::symmetric_residue(&x, &mm), mm));
    }
    Ok(pair(x, mm))
}

pub static CRT1: Op = Op::function(
    "crt1",
    "sympy.ntheory.modular.crt1",
    &[pos("m", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let m = int_items(ctx, &a.value(0))?;
        if m.iter().any(Zero::is_zero) {
            return Err(zero_modulus());
        }
        let (p, e, s) = md::crt1(&m);
        Ok(Value::Tuple(vec![int_val(p), ints(e), ints(s)]))
    },
);

pub static CRT2: Op = Op::function(
    "crt2",
    "sympy.ntheory.modular.crt2",
    &[
        pos("m", Ty::Any),
        pos("v", Ty::Any),
        pos("mm", Ty::Any),
        pos("e", Ty::Any),
        pos("s", Ty::Any),
        opt("symmetric", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let m = int_items(ctx, &a.value(0))?;
        let v = int_items(ctx, &a.value(1))?;
        let mm = as_int(ctx, &a.value(2))?;
        let e = int_items(ctx, &a.value(3))?;
        let s = int_items(ctx, &a.value(4))?;
        if m.iter().any(Zero::is_zero) || mm.is_zero() {
            return Err(zero_modulus());
        }
        let r = md::crt2(&m, &v, &mm, &e, &s);
        if ctx.truthy(&a.value(5))? {
            return Ok(pair(md::symmetric_residue(&r, &mm), mm));
        }
        Ok(pair(r, mm))
    },
);

pub static SOLVE_CONGRUENCE: Op = Op::function(
    "solve_congruence",
    "sympy.ntheory.modular.solve_congruence",
    &[varargs("remainder_modulus_pairs", Ty::Any), varkw("hint")],
    Ty::Any,
    solve_congruence,
);

fn solve_congruence(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let hint = |name: &str, default: bool| -> Result<bool> {
        match a.varkw.iter().find(|(k, _)| k == name) {
            Some((_, v)) => ctx.truthy(v),
            None => Ok(default),
        }
    };
    let symmetric = hint("symmetric", false)?;
    let check = hint("check", true)?;
    let mut pairs = vec![];
    for p in &a.varargs {
        let xs = match p {
            Value::List(xs) | Value::Tuple(xs) => xs.clone(),
            v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "cannot unpack non-iterable {} object",
                    ctx.host.type_name(v)
                )))
            })?,
        };
        if xs.len() != 2 {
            return Err(value_error(if xs.len() < 2 {
                format!("not enough values to unpack (expected 2, got {})", xs.len())
            } else {
                "too many values to unpack (expected 2)".into()
            }));
        }
        pairs.push((as_int(ctx, &xs[0])?, as_int(ctx, &xs[1])?));
    }
    if pairs.is_empty() {
        // `r, m = list(zip(*rm))` (all of no moduli are prime), or the
        // unbound `n` of the empty loop's `else`.
        return Err(NativeError::Core(if check {
            Error::InvalidArgument("not enough values to unpack (expected 2, got 0)".into())
        } else {
            Error::UnboundLocal(
                "cannot access local variable 'n' where it is not associated with a value".into(),
            )
        }));
    }
    if pairs.iter().any(|(_, m)| m.is_zero()) {
        return Err(NativeError::Core(Error::ZeroDivision(
            "integer modulo by zero".into(),
        )));
    }
    let r = bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || md::solve_congruence(&pairs, check));
    let Some((n, m)) = r else {
        return Ok(Value::None);
    };
    if symmetric {
        return Ok(pair(md::symmetric_residue(&n, &m), m));
    }
    Ok(pair(n, m))
}

pub static SYMMETRIC_RESIDUE: Op = Op::function(
    "symmetric_residue",
    "sympy.ntheory.modular.symmetric_residue",
    &[pos("a", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (av, mv) = (a.value(0), a.value(1));
        let big = |v: &Value| match v {
            Value::Int(i) => Some((i.to_big(), false)),
            Value::Expr(e) => match e.as_number() {
                Some(Number::Integer(i)) => Some((i.to_big(), true)),
                _ => None,
            },
            _ => None,
        };
        let (Some((x, xe)), Some((m, me))) = (big(&av), big(&mv)) else {
            // Other operands: Python's own `a <= m // 2` and `a - m`
            // (`symmetric_residue(pi, 0)` is `pi`).
            let unsupported = |op: &str, l: &Value, r: &str| {
                NativeError::Core(Error::Type(format!(
                    "unsupported operand type(s) for {op}: '{}' and '{r}'",
                    ctx.host.type_name(l)
                )))
            };
            let half = ctx
                .host
                .binary_operator("//", &mv, &Value::int(2))?
                .ok_or_else(|| unsupported("//", &mv, "int"))?;
            let le = ctx
                .host
                .binary_operator("<=", &av, &half)?
                .ok_or_else(|| unsupported("<=", &av, ctx.host.type_name(&half).as_ref()))?;
            if ctx.truthy(&le)? {
                return Ok(av);
            }
            return ctx
                .host
                .binary_operator("-", &av, &mv)?
                .ok_or_else(|| unsupported("-", &av, ctx.host.type_name(&mv).as_ref()));
        };
        // `a` itself, or `a - m` (an `Integer` if either is one); `m // 2`
        // is defined for `m = 0`.
        if x <= m.div_floor(&BigInt::from(2)) {
            return Ok(av);
        }
        let d = x - m;
        Ok(if xe || me {
            integer(ctx, d)
        } else {
            int_val(d)
        })
    },
);

pub static NTHROOT_MOD: Op = Op::function(
    "nthroot_mod",
    "sympy.ntheory.residue_ntheory.nthroot_mod",
    &[
        pos("a", Ty::Any),
        pos("n", Ty::Any),
        pos("p", Ty::Any),
        opt("all_roots", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    nthroot_mod,
);

fn nthroot_mod(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `a = a % p` (Python's operator), then `as_int` of each.
    let (x, p) = (a.value(0), a.value(2));
    let x = match (&x, &p) {
        (Value::Int(x), Value::Int(p)) if !p.is_zero() => {
            int_val(x.to_big().mod_floor(&p.to_big()))
        }
        (Value::Int(_), Value::Int(_)) => {
            return Err(NativeError::Core(Error::ZeroDivision(
                "integer modulo by zero".into(),
            )));
        }
        (Value::Float(x), Value::Int(p)) => super::float_mod(*x, p.to_f64())?,
        _ => ctx.host.rem(ctx.core, &x, &p)?,
    };
    let x = as_int(ctx, &x)?;
    let n = as_int(ctx, &a.value(1))?;
    let p = as_int(ctx, &p)?;
    let all = a.value(3);
    if n < BigInt::one() {
        return Err(value_error("n should be positive"));
    }
    if p < BigInt::one() {
        return Err(value_error("p should be positive"));
    }
    if n.is_one() {
        return Ok(if ctx.truthy(&all)? {
            ints(vec![x])
        } else {
            int_val(x)
        });
    }
    if n == BigInt::from(2) {
        return super::sqrt_mod_ints(ctx, x, p, ctx.truthy(&all)?);
    }
    let ret = bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || bela_ntheory::residue::nthroot_mod(&x, &n, &p))
        .map_err(ve)?;
    if ctx.truthy(&all)? {
        return Ok(ints(ret));
    }
    Ok(ret.into_iter().next().map_or(Value::None, int_val))
}
