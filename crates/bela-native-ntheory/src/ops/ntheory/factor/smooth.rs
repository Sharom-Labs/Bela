//! `smoothness_p` (its tuple, string and dict forms) and Pollard's rho
//! (a callable `F` through the host) and `p - 1` methods.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, ToPrimitive, Zero};
use bela_core::{Error, Node};
use bela_ntheory::factor as nf;
use bela_ntheory::rng::PyRandom;

use super::super::{index, int_of, int_val, value_error, ve};
use super::{Opts, factorint_value, small_int, unsortable};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::n7_calls::{Arith, binary};
use crate::value::Value;

pub static SMOOTHNESS_P: Op = Op::function(
    "smoothness_p",
    "sympy.ntheory.factor_.smoothness_p",
    &[
        pos("n", Ty::Any),
        opt("m", Ty::Any, Lit::Int(-1)),
        opt("power", Ty::Any, Lit::Int(0)),
        opt("visual", Ty::Any, Lit::None),
    ],
    Ty::Any,
    smoothness_p,
);

/// `visual`'s three states: `True` (`== 1`), `False` (`== 0`), else None.
fn tri(ctx: &Ctx<'_>, v: &Value) -> Result<Option<bool>> {
    if ctx.host.eq(v, &Value::int(1))? {
        return Ok(Some(true));
    }
    if ctx.host.eq(v, &Value::int(0))? {
        return Ok(Some(false));
    }
    Ok(None)
}

/// Python's `int(s)` of a string.
fn int_text(s: &str) -> Result<BigInt> {
    let t = s.trim().replace('_', "");
    t.parse::<BigInt>()
        .map_err(|_| value_error(format!("invalid literal for int() with base 10: '{s}'")))
}

/// The `{p: M}` of `smoothness_p`'s visual text.
fn parse_visual(text: &str) -> Result<Vec<(Value, Value)>> {
    let mut d: Vec<(BigInt, BigInt)> = vec![];
    for li in text.lines() {
        let head = li.split("has").next().unwrap_or("");
        let Some(rhs) = head.split('=').nth(1) else {
            return Err(NativeError::Core(Error::Index(
                "list index out of range".into(),
            )));
        };
        let parts: Vec<&str> = rhs.split("**").collect();
        let vals = parts
            .iter()
            .map(|p| int_text(p))
            .collect::<Result<Vec<_>>>()?;
        if vals.len() != 2 {
            let msg = if vals.len() < 2 {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    vals.len()
                )
            } else {
                "too many values to unpack (expected 2)".to_string()
            };
            return Err(value_error(msg));
        }
        let (k, v) = (vals[0].clone(), vals[1].clone());
        match d.iter_mut().find(|(x, _)| *x == k) {
            Some(slot) => slot.1 = v,
            None => d.push((k, v)),
        }
    }
    Ok(d.into_iter()
        .map(|(k, v)| (int_val(k), int_val(v)))
        .collect())
}

fn smoothness_p(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (n, m, power, visual) = (a.value(0), a.value(1), a.value(2), a.value(3));
    let visual = tri(ctx, &visual)?;
    if let Some(s) = ctx.string_value(&n) {
        if visual == Some(true) {
            return Ok(n.clone());
        }
        let d = parse_visual(&s)?;
        if visual.is_none() {
            return Ok(Value::Dict(d));
        }
        return smoothness_of(
            ctx,
            &Value::Dict(d),
            &Value::int(-1),
            &Value::int(0),
            Some(false),
        );
    }
    smoothness_of(ctx, &n, &m, &power, visual)
}

fn smoothness_of(
    ctx: &Ctx<'_>,
    n: &Value,
    m: &Value,
    power: &Value,
    visual: Option<bool>,
) -> Result<Value> {
    let k1 = !ctx.truthy(power)?;
    let rv = if let Value::Tuple(_) = n {
        n.clone()
    } else {
        let facs = factorint_value(
            ctx,
            n,
            &Opts::default_with(Value::None, Value::Bool(false)),
            &Value::Bool(false),
            false,
        )?;
        let items = match facs {
            Value::Dict(kv) => kv,
            v => match ctx.items(&v)? {
                Some(crate::context::Items::Mapping(kv)) => kv,
                _ => vec![],
            },
        };
        let mut rows = Vec::with_capacity(items.len());
        for (f, mm) in items {
            let fm = binary(ctx, Arith::Add, &f, m)?;
            let args =
                crate::bind::bind(&super::SMOOTHNESS, vec![fm], Vec::<(&str, Value)>::new())?;
            let sm = super::SMOOTHNESS.run(ctx, &args)?;
            let Value::Tuple(sm) = sm else {
                return Err(value_error("smoothness"));
            };
            let key = small_int(if k1 { &sm[0] } else { &sm[sm.len() - 1] })
                .ok_or_else(|| unsortable(ctx, &sm[0]))?;
            let fk = small_int(&f).ok_or_else(|| unsortable(ctx, &f))?;
            let mut inner = vec![mm];
            inner.extend(sm);
            rows.push(((key, fk), Value::Tuple(vec![f, Value::Tuple(inner)])));
        }
        rows.sort_by(|x, y| x.0.cmp(&y.0));
        Value::Tuple(vec![
            m.clone(),
            Value::List(rows.into_iter().map(|(_, r)| r).collect()),
        ])
    };
    let plain = matches!(n, Value::Int(_))
        || matches!(n, Value::Expr(e) if matches!(e.node(), Node::Mul(_)));
    if visual == Some(false) || (visual != Some(true) && plain) {
        return Ok(rv);
    }
    // `'p**i=%i**%i has p%+i B=%i, B-pow=%i' % tuple(dat)` of each
    // flattened row with `m` inserted third.
    let rows = match &rv {
        Value::Tuple(xs) if xs.len() > 1 => match &xs[1] {
            Value::List(r) | Value::Tuple(r) => r.clone(),
            _ => vec![],
        },
        _ => vec![],
    };
    let mut lines = vec![];
    for row in rows {
        let mut flat = vec![];
        flatten(&row, &mut flat);
        flat.insert(2.min(flat.len()), m.clone());
        if flat.len() != 5 {
            return Err(NativeError::Core(Error::Type(
                "not enough arguments for format string".into(),
            )));
        }
        let ints = flat
            .iter()
            .map(|v| int_of(ctx, v))
            .collect::<Result<Vec<_>>>()?;
        let sign = if ints[2] < BigInt::zero() { "" } else { "+" };
        lines.push(format!(
            "p**i={}**{} has p{sign}{} B={}, B-pow={}",
            ints[0], ints[1], ints[2], ints[3], ints[4]
        ));
    }
    Ok(Value::Str(lines.join("\n").into()))
}

fn flatten(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::List(xs) | Value::Tuple(xs) => xs.iter().for_each(|x| flatten(x, out)),
        v => out.push(v.clone()),
    }
}

pub static POLLARD_RHO: Op = Op::function(
    "pollard_rho",
    "sympy.ntheory.factor_.pollard_rho",
    &[
        pos("n", Ty::Any),
        opt("s", Ty::Any, Lit::Int(2)),
        opt("a", Ty::Any, Lit::Int(1)),
        opt("retries", Ty::Any, Lit::Int(5)),
        opt("seed", Ty::Any, Lit::Int(1234)),
        opt("max_steps", Ty::Any, Lit::None),
        opt("F", Ty::Any, Lit::None),
    ],
    Ty::Any,
    pollard_rho,
);

fn pollard_rho(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = int_of(ctx, &a.value(0))?;
    if n < BigInt::from(5) {
        return Err(value_error("pollard_rho should receive n > 4"));
    }
    let s = index(ctx, &a.value(1))?;
    let mut c = index(ctx, &a.value(2))?;
    let retries = index(ctx, &a.value(3))?;
    let seed = index(ctx, &a.value(4))?;
    let max_steps = match a.value(5) {
        v if !ctx.truthy(&v)? => None,
        v => Some(index(ctx, &v)?.to_u64().unwrap_or(u64::MAX)),
    };
    let f = a.value(6);
    let retries_u = retries.to_u64().unwrap_or(0);
    if !ctx.truthy(&f)? {
        return nf::pollard_rho(&n, &s, &c, retries_u, &seed, max_steps)
            .map(|g| g.map_or(Value::None, int_val))
            .map_err(ve);
    }
    // The first round with the given `F`, then the default `x**2 + a`.
    let mut rng = PyRandom::new(&(&seed + &retries));
    let mut v = s;
    let over = |j: u64| max_steps.is_some_and(|ms| j > ms);
    let call = |x: &BigInt| -> Result<BigInt> {
        index(ctx, &ctx.host.call(&f, vec![int_val(x.clone())])?)
    };
    let mut first = true;
    let rounds = (retries + 1u32).to_u64().unwrap_or(0);
    for _ in 0..rounds {
        let mut u = v.clone();
        let mut j = 0u64;
        loop {
            if over(j) {
                break;
            }
            j += 1;
            if first {
                u = call(&u)?;
                v = call(&call(&v)?)?;
            } else {
                let step = |x: &BigInt| (x * x + &c).mod_floor(&n);
                u = step(&u);
                v = step(&step(&v));
            }
            let g = (&u - &v).gcd(&n);
            if g.is_one() {
                continue;
            }
            if g == n {
                break;
            }
            return Ok(int_val(g));
        }
        v = rng.randint(&BigInt::zero(), &(&n - 1));
        c = rng.randint(&BigInt::one(), &(&n - 3));
        first = false;
    }
    Ok(Value::None)
}

pub static POLLARD_PM1: Op = Op::function(
    "pollard_pm1",
    "sympy.ntheory.factor_.pollard_pm1",
    &[
        pos("n", Ty::Any),
        opt("B", Ty::Any, Lit::Int(10)),
        opt("a", Ty::Any, Lit::Int(2)),
        opt("retries", Ty::Any, Lit::Int(0)),
        opt("seed", Ty::Any, Lit::Int(1234)),
    ],
    Ty::Any,
    |ctx, a| {
        let n = int_of(ctx, &a.value(0))?;
        let b = a.value(1);
        if n < BigInt::from(4) || ctx.host.compare("<", &b, &Value::int(3))? {
            return Err(value_error("pollard_pm1 should receive n > 3 and B > 2"));
        }
        let b = index(ctx, &b)?.to_u64().unwrap_or(u64::MAX);
        // SymPy's loop draws `sieve.primerange(2, B + 1)`: the engine's
        // `pollard_pm1` grows the shared sieve.
        let x = index(ctx, &a.value(2))?;
        let retries = index(ctx, &a.value(3))?.to_u64().unwrap_or(0);
        let seed = index(ctx, &a.value(4))?;
        nf::pollard_pm1(&n, b, &x, retries, &seed)
            .map(|g| g.map_or(Value::None, int_val))
            .map_err(ve)
    },
);
