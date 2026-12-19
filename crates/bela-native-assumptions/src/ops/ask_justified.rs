//! The shared by-name operation for an opt-in justified assumption query.

use crate::assumptions_context::{context_items, global};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static ASK_JUSTIFIED: Op = Op::function(
    "assumptions.ask_justified",
    "sympy_bela.assumptions.ask_justified",
    &[
        pos("query", Ty::Expr),
        opt("assumptions", Ty::Expr, Lit::Bool(true)),
        opt("context", Ty::Any, Lit::None),
    ],
    Ty::Any,
    ask,
);
crate::register_ops! { ASK_JUSTIFIED, }

fn ask(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let query = ctx.sympify_expr(&args.value(0))?;
    let assumptions = ctx.sympify_expr(&args.value(1))?;
    let ambient = global(ctx)?;
    let scoped = match args.value(2) {
        Value::None => ambient.clone(),
        value => context_items(ctx, &value)?,
    };
    let result = bela_assumptions_checked::ask_justified(
        ctx.core,
        &query,
        &assumptions,
        &scoped,
        &ambient,
    )?;
    Ok(record_value(result.to_json()))
}

fn record_value(json: serde_json::Value) -> Value {
    use serde_json::Value as Json;
    match json {
        Json::Null => Value::None,
        Json::Bool(b) => Value::Bool(b),
        Json::String(s) => Value::Str(s.into()),
        Json::Number(i) => Value::int(i.as_i64().expect("wire counters are small integers")),
        Json::Array(items) => Value::List(items.into_iter().map(record_value).collect()),
        Json::Object(fields) => Value::Dict(
            fields
                .into_iter()
                .map(|(k, v)| (Value::Str(k.into()), record_value(v)))
                .collect(),
        ),
    }
}
