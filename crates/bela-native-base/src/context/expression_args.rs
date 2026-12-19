//! Existing expression argument/container mechanics, shared across owners.
use crate::{Args, Ctx, Result, Value};
use bela_core::{Compound, Error, Expr};

pub fn e(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Expr> {
    if let Some(Value::Expr(e)) = a.given(i) {
        return Ok(e.clone());
    }
    ctx.sympify_expr(&a.value(i))
}
pub fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) | Value::FrozenSet(xs) => {
            return Ok(xs.clone());
        }
        Value::Expr(e)
            if matches!(
                e.node(),
                bela_core::Node::Compound(Compound::Tuple | Compound::FiniteSet, _)
            ) =>
        {
            return Ok(e.args().iter().cloned().map(Value::Expr).collect());
        }

        _ => {}
    }
    ctx.host.iter_items(v, false)?.ok_or_else(|| {
        Error::Type(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(v)
        ))
        .into()
    })
}
pub fn es(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    let converted;
    let xs = match v {
        Value::List(xs) | Value::Tuple(xs) => xs,
        _ => {
            converted = items(ctx, v)?;
            &converted
        }
    };
    xs.iter()
        .map(|x| match x {
            Value::Expr(e) => Ok(e.clone()),
            _ => ctx.sympify_expr(x),
        })
        .collect()
}
pub fn list(xs: Vec<Expr>) -> Value {
    Value::List(xs.into_iter().map(Value::Expr).collect())
}
