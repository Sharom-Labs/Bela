//! Mechanical iterable/global assumption-context transport; no query algorithms.
use crate::{Ctx, Items, NativeError, Result, Value};
use bela_core::{Error, Expr};

/// The items of an assumption context (any iterable), sympified.
pub fn context_items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    let items = match v {
        Value::Builtin("global_assumptions") => return ctx.host.global_assumptions(),
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => xs.clone(),
        v => match ctx.items(v)? {
            Some(Items::Sequence(xs) | Items::Set(xs)) => xs,
            Some(Items::Mapping(kv)) => kv.into_iter().map(|(k, _)| k).collect(),
            None => {
                return Err(NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(v)
                ))));
            }
        },
    };
    items.iter().map(|x| ctx.sympify_expr(x)).collect()
}

/// The global assumptions, sympified.
pub fn global(ctx: &Ctx<'_>) -> Result<Vec<Expr>> {
    context_items(ctx, &Value::Builtin("global_assumptions"))
}
