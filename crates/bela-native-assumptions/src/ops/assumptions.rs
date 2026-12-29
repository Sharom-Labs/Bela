//! `sympy.assumptions`: `ask` and `refine` over values.
//!
//! The query runs in the engine (`bela_assumptions`: known facts,
//! the predicates' handlers, the SAT solver); the kernels convert the
//! arguments in SymPy's order and read the assumption contexts. The
//! default `context` is SymPy's `global_assumptions` (the named default
//! `global_assumptions`), which the host holds ([`Host::global_assumptions`];
//! natively empty).
//!
//! [`Host::global_assumptions`]: crate::Host::global_assumptions
use bela_assumptions::prelude::LraSataskContext as _;
use bela_assumptions::prelude::RefineContext as _;
use bela_assumptions::prelude::SataskContext as _;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;

use bela_core::Error;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static ASK: Op = Op::function(
    "ask",
    "sympy.assumptions.ask.ask",
    &[
        pos("proposition", Ty::Expr),
        opt("assumptions", Ty::Expr, Lit::Bool(true)),
        opt("context", Ty::Any, Lit::Name("global_assumptions")),
    ],
    Ty::Any,
    ask,
);

pub static REFINE: Op = Op::function(
    "refine",
    "sympy.assumptions.refine.refine",
    &[
        pos("expr", Ty::Any),
        opt("assumptions", Ty::Expr, Lit::Bool(true)),
    ],
    Ty::Any,
    refine,
);

pub use crate::assumptions_context::{context_items, global};

fn fuzzy(r: Option<bool>) -> Value {
    r.map_or(Value::None, Value::Bool)
}

/// `ask(proposition, assumptions=True, context=global_assumptions)`.
fn ask(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = ctx.sympify_expr(&a.value(0))?;
    let assumptions = ctx.sympify_expr(&a.value(1))?;
    let context = context_items(ctx, &a.value(2))?;
    let global = global(ctx)?;
    Ok(fuzzy(ctx.core.ask(&p, &assumptions, &context, &global)?))
}

/// `refine(expr, assumptions=True)`: anything that is not a `Basic` is
/// returned unchanged.
fn refine(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = ctx.own_expression(a.value(0))?;
    let e = match &v {
        Value::Expr(e) => e.clone(),
        Value::Payload(__n16_payload_0)
            if bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            v.to_expr().expect("a poly")
        }
        _ => return Ok(v),
    };
    let assumptions = ctx.sympify_expr(&a.value(1))?;
    let global = global(ctx)?;
    Ok(Value::Expr(ctx.core.refine(&e, &assumptions, &global)?))
}

pub static SATASK: Op = Op::function(
    "satask",
    "sympy.assumptions.satask.satask",
    &[
        pos("proposition", Ty::Expr),
        opt("assumptions", Ty::Expr, Lit::Bool(true)),
        opt("context", Ty::Any, Lit::Name("global_assumptions")),
        opt("use_known_facts", Ty::Truthy, Lit::Bool(true)),
        opt("iterations", Ty::Any, Lit::Name("oo")),
    ],
    Ty::Any,
    satask,
);

/// `satask(proposition, assumptions=True, context=global_assumptions,
/// use_known_facts=True, iterations=oo)`: the SAT solver over the known
/// facts and the class facts of the expressions involved (all of them:
/// a finite `iterations` bound is not supported natively).
fn satask(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = ctx.sympify_expr(&a.value(0))?;
    let assumptions = ctx.sympify_expr(&a.value(1))?;
    let context = context_items(ctx, &a.value(2))?;
    let use_known_facts = ctx.truthy(&a.value(3))?;
    let unbounded = match a.value(4) {
        Value::Builtin("oo") => true,
        Value::Expr(e) => e == ctx.core.special(bela_core::Special::Infinity),
        _ => false,
    };
    if !unbounded {
        return Err(NativeError::Core(Error::Unsupported(
            "satask with a finite number of iterations".into(),
        )));
    }
    Ok(fuzzy(ctx.core.satask(
        &p,
        &assumptions,
        &context,
        use_known_facts,
    )?))
}

fn lra_result<T>(r: std::result::Result<T, bela_logic::lra::LraError>) -> Result<T> {
    match r {
        Ok(v) => Ok(v),
        Err(bela_logic::lra::LraError::Unhandled(m)) => Err(Error::LraUnhandled(m).into()),
        Err(bela_logic::lra::LraError::Other(e)) => Err(e.into()),
    }
}
pub static OLD_PREDICATES: Op = Op::function(
    "extract_pred_from_old_assum",
    "sympy.assumptions.lra_satask.extract_pred_from_old_assum",
    &[pos("all_exprs", Ty::Any)],
    Ty::Any,
    |c, a| {
        let it = c.host.iterator(&a.value(0))?;
        let mut out = vec![];
        while let Some(v) = c.host.next_item(&it)? {
            if let Some(e) = c.host.basic_expr(&v)? {
                out.extend(
                    lra_result(c.core.pred_from_old_assum(&[e]))?
                        .into_iter()
                        .map(Value::Expr),
                );
            }
        }
        Ok(Value::List(out))
    },
);
