//! `ratsimpmodprime` (`sympy.simplify.ratsimp`): the options through the
//! shared polys options processor.
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_polys::orderings::MonomialOrder;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, pos, varargs, varkw};
use crate::ops::polys::options::Options;
use crate::value::Value;

pub static RATSIMPMODPRIME: Op = Op::function(
    "ratsimpmodprime",
    "sympy.simplify.ratsimp.ratsimpmodprime",
    &[
        pos("expr", Ty::Expr),
        pos("G", Ty::Any),
        varargs("gens", Ty::Any),
        kwonly("quick", Ty::Truthy, Lit::Bool(true)),
        kwonly("polynomial", Ty::Truthy, Lit::Bool(false)),
        varkw("args"),
    ],
    Ty::Expr,
    ratsimpmodprime,
);

/// The items of the list `G` (SymPy concatenates `[num, denom] + G`).
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) => Ok(xs.clone()),
        v => Err(NativeError::Core(Error::Type(format!(
            "can only concatenate list (not \"{}\") to list",
            ctx.host.type_name(v)
        )))),
    }
}

fn ratsimpmodprime(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(ctx, 0)?;
    let g = items(ctx, &a.value(1))?
        .iter()
        .map(|x| ctx.sympify_expr(x))
        .collect::<Result<Vec<_>>>()?;
    let mut args = a.varkw.clone();
    let order = match args.iter().position(|(k, _)| k == "order") {
        Some(i) => {
            let (_, o) = args.remove(i);
            let name = ctx.host.to_str(&o)?;
            MonomialOrder::from_name(&name).ok_or_else(|| {
                NativeError::Core(Error::InvalidArgument(format!(
                    "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{name}'"
                )))
            })?
        }
        None => MonomialOrder::default(),
    };
    let opts = Options::build(ctx, &a.varargs, &args)?.poly_opts();
    let (quick, polynomial) = (a.truthy(ctx, 3)?, a.truthy(ctx, 4)?);
    let c = ctx.core;
    let r = ctx.detached(|| c.ratsimpmodprime(&e, &g, &opts, order, quick, polynomial))?;
    Ok(Value::Expr(r))
}
