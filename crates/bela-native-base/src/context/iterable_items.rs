//! Existing iterable-value extraction; no solver algorithm or flags.
use crate::{Ctx, Items, Result, Value};
use bela_core::{Compound, Node};

pub fn iterable_items(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => Some(xs.clone()),
        Value::Str(_) | Value::Dict(_) | Value::None | Value::Bool(_) | Value::Int(_) => None,
        Value::Float(_) | Value::Class(_) | Value::Builtin(_) => None,
        // SymPy's iterable objects: `Tuple`, `FiniteSet` (its items),
        // explicit matrices (their entries).
        Value::Expr(_)
            if crate::payload::flags(v).contains(crate::payload::ValueFlags::ITERABLE) =>
        {
            ctx.host.iter_items(v, false)?
        }
        Value::Expr(e)
            if matches!(
                e.node(),
                Node::Compound(Compound::Tuple | Compound::FiniteSet, _)
            ) =>
        {
            Some(e.args().iter().cloned().map(Value::Expr).collect())
        }
        Value::Expr(e)
            if matches!(
                e.node(),
                Node::Number(_)
                    | Node::Symbol(_)
                    | Node::Add(_)
                    | Node::Mul(_)
                    | Node::Pow(_)
                    | Node::Special(_)
                    | Node::Apply(..)
                    | Node::Func(..)
            ) =>
        {
            None
        }
        // Another SymPy object iterates as it defines (`_iterable`, else
        // `iter()`: a `GroebnerBasis`).
        Value::Expr(_) => {
            if ctx.host.has_attr(v, "_iterable") && !ctx.host.flag(v, "_iterable") {
                None
            } else {
                ctx.host.iter_items(v, false)?
            }
        }
        value if value.is_retained_expression() => None,
        value if crate::owner::native_result(value) => ctx.host.iter_items(value, false)?,
        // A string is one value, however the host passes it.
        v if ctx.string_value(v).is_some() => None,
        v => match ctx.host.items(v)? {
            Some(Items::Mapping(_)) | None => None,
            Some(Items::Sequence(xs) | Items::Set(xs)) => Some(xs),
        },
    })
}
