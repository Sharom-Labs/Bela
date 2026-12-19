//! `LC`, `LM`, `LT`, `degree` and `total_degree` of
//! `sympy.polys.polytools`.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyBasicContext as _;
use bela_polytools::prelude::PolytoolsDegreeContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_polytools::poly::Poly;

use super::options::Order;
use super::polify::polify;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

const ONE: &[Param] = &[pos("f", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")];

pub static LC: Op = Op::function("LC", "sympy.polys.polytools.LC", ONE, Ty::Any, lc);
pub static LM: Op = Op::function("LM", "sympy.polys.polytools.LM", ONE, Ty::Any, lm);
pub static LT: Op = Op::function("LT", "sympy.polys.polytools.LT", ONE, Ty::Any, lt);
pub static DEGREE: Op = Op::function(
    "degree",
    "sympy.polys.polytools.degree",
    &[pos("f", Ty::Basic), opt("gen", Ty::Basic, Lit::Int(0))],
    Ty::Any,
    degree,
);
pub static TOTAL_DEGREE: Op = Op::function(
    "total_degree",
    "sympy.polys.polytools.total_degree",
    &[pos("f", Ty::Expr), varargs("gens", Ty::Expr)],
    Ty::Any,
    total_degree,
);

/// `Poly.terms(order)`: `(monomial, coefficient)` from the largest
/// monomial under `order` down.
pub fn terms(ctx: &Ctx<'_>, p: &Poly, order: &Order) -> Result<Vec<(Vec<usize>, Expr)>> {
    let mut ts = ctx.core.poly_terms(p);
    match order {
        Order::Builtin(o) => {
            let o = *o;
            ts.sort_by(|a, b| o.cmp(&b.0, &a.0));
            Ok(ts)
        }
        // `sorted(terms, key=lambda t: order(t[0]), reverse=True)`.
        Order::Host(key) => {
            let mut keyed = Vec::with_capacity(ts.len());
            for (m, c) in ts {
                let mv = Value::Tuple(m.iter().map(|&e| Value::int(e as i64)).collect());
                keyed.push((ctx.host.call(key, vec![mv])?, m, c));
            }
            let mut unorderable = false;
            keyed.sort_by(|a, b| {
                cmp_keys(&b.0, &a.0).unwrap_or_else(|| {
                    unorderable = true;
                    std::cmp::Ordering::Equal
                })
            });
            if unorderable {
                return Err(NativeError::Core(Error::Unsupported(
                    "monomial keys that are not tuples of numbers".into(),
                )));
            }
            Ok(keyed.into_iter().map(|(_, m, c)| (m, c)).collect())
        }
    }
}

/// Python's ordering of two monomial keys (numbers, or tuples and lists
/// of them compared item by item); None when not natively comparable.
fn cmp_keys(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    fn number(v: &Value) -> Option<num_rational::BigRational> {
        match v {
            Value::Int(i) => Some(num_rational::BigRational::from_integer(i.to_big())),
            Value::Bool(b) => Some(num_rational::BigRational::from_integer(
                i64::from(*b).into(),
            )),
            Value::Expr(e) => e.as_number().and_then(|n| n.to_big_rational()),
            _ => None,
        }
    }
    match (a, b) {
        (Value::Tuple(x) | Value::List(x), Value::Tuple(y) | Value::List(y)) => {
            for (p, q) in x.iter().zip(y) {
                match cmp_keys(p, q)? {
                    std::cmp::Ordering::Equal => {}
                    o => return Some(o),
                }
            }
            Some(x.len().cmp(&y.len()))
        }
        _ => Some(number(a)?.cmp(&number(b)?)),
    }
}

/// The monomial `x**i*y**j*...` of exponents `m` in `p`'s generators.
pub fn monomial(ctx: &Ctx<'_>, p: &Poly, m: &[usize]) -> Result<Expr> {
    let c = ctx.core;
    let mut factors = Vec::with_capacity(m.len());
    for (g, &e) in p.gens.iter().zip(m) {
        factors.push(c.pow(g, &c.integer(e as i64))?);
    }
    Ok(c.mul(factors)?)
}

/// The leading term of `f` under `opt.order`.
fn leading(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<(Poly, Vec<usize>, Expr)> {
    let (ps, opt) = polify(ctx, a, name, 1, &["polys"])?;
    let p = ps.into_iter().next().expect("one").0;
    let (m, k) = terms(ctx, &p, &opt.order())?
        .into_iter()
        .next()
        .expect("a term");
    Ok((p, m, k))
}

fn lc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (_, _, k) = leading(ctx, a, "LC")?;
    Ok(Value::Expr(k))
}

fn lm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, m, _) = leading(ctx, a, "LM")?;
    Ok(Value::Expr(monomial(ctx, &p, &m)?))
}

fn lt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, m, k) = leading(ctx, a, "LT")?;
    let mono = monomial(ctx, &p, &m)?;
    Ok(Value::Expr(ctx.core.mul([k, mono])?))
}

/// An argument as an expression, a poly as its node.
fn node(ctx: &Ctx<'_>, v: &Value, strict: bool) -> Result<Expr> {
    if let Some((p, pure)) = ctx.poly_of(v)? {
        return Ok(ctx.core.poly_node(&p, pure));
    }
    if strict {
        ctx.convert(v)
    } else {
        ctx.sympify_expr(v)
    }
}

fn degree(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = node(ctx, &a.value(0), true)?;
    let g = node(ctx, &a.value(1), true)?;
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| core.polys_degree(&f, &g))?))
}

fn total_degree(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = node(ctx, &a.value(0), false)?;
    let gens = a.varargs_exprs(ctx)?;
    let core = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| core.polys_total_degree(&f, &gens))?,
    ))
}
