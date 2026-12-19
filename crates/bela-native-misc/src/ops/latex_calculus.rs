//! Lark calculus grammar; constructors and their validation stay in shared Rust.
use crate::context::readers::list;
use crate::op::{Ty, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use bela_core::{Compound, Error, Node};
fn at(v: &[Value], i: isize) -> Result<Value> {
    let i = if i < 0 { v.len() as isize + i } else { i };
    v.get(i as usize)
        .cloned()
        .ok_or_else(|| Error::Index("list index out of range".into()).into())
}
fn eq(ctx: &Ctx<'_>, v: &Value, text: &str) -> Result<bool> {
    if let Value::RuntimeObject(o) = v
        && o.class == "lark.Token"
    {
        return Ok(o.text.as_deref() == Some(text));
    }
    ctx.host.eq(v, &Value::str(text))
}
fn find(ctx: &Ctx<'_>, v: &[Value], text: &str, start: usize) -> Result<Option<usize>> {
    for (i, x) in v.iter().enumerate().skip(start) {
        if eq(ctx, x, text)? {
            return Ok(Some(i));
        }
    }
    Ok(None)
}
fn index(ctx: &Ctx<'_>, v: &[Value], text: &str, start: usize) -> Result<usize> {
    find(ctx, v, text, start)?
        .ok_or_else(|| Error::InvalidArgument(format!("'{text}' is not in list")).into())
}
fn unpack(ctx: &Ctx<'_>, v: &Value, n: usize) -> Result<Vec<Value>> {
    let iter = ctx.host.iterator(v)?;
    let mut out = Vec::new();
    for _ in 0..n {
        match ctx.host.next_item(&iter)? {
            Some(v) => out.push(v),
            None => {
                return Err(Error::InvalidArgument(format!(
                    "not enough values to unpack (expected {n}, got {})",
                    out.len()
                ))
                .into());
            }
        }
    }
    if ctx.host.next_item(&iter)?.is_some() {
        let length = if ctx.host.cpython_minor() >= 14
            && matches!(ctx.host.type_name(v).as_str(), "list" | "tuple")
        {
            Some(ctx.host.sequence_len(v)?)
        } else {
            None
        };
        return Err(Error::InvalidArgument(match length {
            Some(length) => format!("too many values to unpack (expected {n}, got {length})"),
            None => format!("too many values to unpack (expected {n})"),
        })
        .into());
    }
    Ok(out)
}
type Bounds = (Option<usize>, Option<usize>, Option<Value>, Option<Value>);
fn bounds(ctx: &Ctx<'_>, v: &[Value]) -> Result<Bounds> {
    let under = find(ctx, v, "_", 0)?;
    let caret = find(ctx, v, "^", 0)?;
    let lower = match under {
        Some(i) if i > 0 => Some(at(v, i as isize + 1)?),
        _ => None,
    };
    let upper = match caret {
        Some(i) if i > 0 => Some(at(v, i as isize + 1)?),
        _ => None,
    };
    Ok((
        under,
        caret,
        lower.filter(|v| !v.is_none()),
        upper.filter(|v| !v.is_none()),
    ))
}
fn limits(lower: Option<Value>, upper: Option<Value>) -> Result<Option<(Value, Value)>> {
    Ok(match (lower, upper) {
        (Some(l), Some(u)) => Some((l, u)),
        (Some(_), None) => {
            return Err(NativeError::LatexParsing(
                "Lower bound for the integral was found, but upper bound was not found.".into(),
            ));
        }
        (None, Some(_)) => {
            return Err(NativeError::LatexParsing(
                "Upper bound for the integral was found, but lower bound was not found.".into(),
            ));
        }
        _ => None,
    })
}
fn integral(ctx: &Ctx<'_>, f: Value, x: Value, limits: Option<(Value, Value)>) -> Result<Value> {
    let symbol = if let Some((l, u)) = limits {
        Value::Tuple(vec![x, l, u])
    } else {
        x
    };
    super::concrete::integral_new(ctx, Compound::Integral, f, &[symbol], vec![])
}
fn direction(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) => match e.node() {
            Node::Symbol(s) => Ok(s.name().into()),
            _ => unreachable!(),
        },
        other => ctx.host.str_arg(other).ok_or_else(|| {
            Error::Type(format!(
                "direction must be of type basestring or Symbol, not {}",
                ctx.host.type_repr(other)
            ))
            .into()
        }),
    }
}
fn rule(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = list(ctx, &a.value(1))?;
    Ok(match a.op.short_name() {
        "normal_integral" => {
            let (under, caret, lower, upper) = bounds(ctx, &v)?;
            let differential = if ctx
                .host
                .has_attr(&a.value(0), "_extract_differential_symbol")
            {
                ctx.host.call_method(
                    &a.value(0),
                    "_extract_differential_symbol",
                    vec![a.value(1)],
                    vec![],
                )?
            } else {
                let mut found = Value::None;
                for text in ["d", r"\text{d}", r"\mathrm{d}"] {
                    if find(ctx, &v, text, 0)?.is_some() {
                        found = Value::str(text);
                        break;
                    }
                }
                found
            };
            if differential.is_none() {
                return Err(NativeError::LatexParsing("Differential symbol was not found in the expression.Valid differential symbols are \"d\", \"\\text{d}, and \"\\mathrm{d}\".".into()));
            }
            let position = if let Value::Str(text) = &differential {
                index(ctx, &v, text, 0)?
            } else {
                let mut found = None;
                for (i, x) in v.iter().enumerate() {
                    if ctx.host.eq(x, &differential)? {
                        found = Some(i);
                        break;
                    }
                }
                match found {
                    Some(i) => i,
                    None => {
                        return Err(Error::InvalidArgument(format!(
                            "{} is not in list",
                            ctx.host.repr(&differential)?
                        ))
                        .into());
                    }
                }
            } + 1;
            let x = at(&v, position as isize)?;
            let limits = limits(lower, upper)?;
            let empty = under.is_some_and(|i| i + 3 == position)
                || caret.is_some_and(|i| i + 3 == position)
                || position == 2;
            integral(
                ctx,
                if empty {
                    Value::int(1)
                } else {
                    at(&v, position as isize - 2)?
                },
                x,
                limits,
            )?
        }
        "group_curly_parentheses_int" => match v.len() {
            3 => Value::Tuple(vec![Value::int(1), at(&v, 1)?]),
            4 => Value::Tuple(vec![at(&v, 1)?, at(&v, 2)?]),
            _ => Value::None,
        },
        "special_fraction" => {
            let parts = unpack(ctx, &at(&v, 1)?, 2)?;
            let denominator = ctx.sympify_expr(&at(&v, 2)?)?;
            let inverse = if bela_core::parameters::evaluate() {
                ctx.core.pow(&denominator, &ctx.core.integer(-1))?
            } else {
                ctx.core
                    .pow_unevaluated(&denominator, &ctx.core.integer(-1))?
            };
            let numerator = ctx.sympify_expr(&parts[0])?;
            let quotient = if bela_core::parameters::evaluate() {
                ctx.core.mul([numerator, inverse])?
            } else {
                ctx.core.mul_unevaluated(vec![numerator, inverse])?
            };
            Value::Tuple(vec![Value::Expr(quotient), parts[1].clone()])
        }
        "integral_with_special_fraction" => {
            let (_, _, lower, upper) = bounds(ctx, &v)?;
            let limits = limits(lower, upper)?;
            let parts = unpack(ctx, &at(&v, -1)?, 2)?;
            integral(ctx, parts[0].clone(), parts[1].clone(), limits)?
        }
        "group_curly_parentheses_special" => {
            let under = index(ctx, &v, "_", 0)?;
            let caret = index(ctx, &v, "^", 0)?;
            let left = index(ctx, &v, "{", under)?;
            let right = index(ctx, &v, "}", under)?;
            let bottom = &v[left + 1..right.max(left + 1)];
            Value::Tuple(vec![
                at(bottom, 0)?,
                at(bottom, -1)?,
                at(&v, caret as isize + 1)?,
            ])
        }
        "summation" | "product" => {
            let kind = if a.op.short_name() == "summation" {
                Compound::Sum
            } else {
                Compound::Product
            };
            super::concrete::limits_new(ctx, kind, at(&v, 2)?, &[at(&v, 1)?])?
        }
        "limit_dir_expr" => {
            let caret = index(ctx, &v, "^", 0)?;
            let direction = at(
                &v,
                if find(ctx, &v, "{", 0)?.is_some() {
                    index(ctx, &v, "{", caret)? as isize + 1
                } else {
                    caret as isize + 1
                },
            )?;
            let dir = if eq(ctx, &direction, "+")? {
                "+"
            } else if eq(ctx, &direction, "-")? {
                "-"
            } else {
                "+-"
            };
            Value::Tuple(vec![at(&v, 0)?, Value::str(dir)])
        }
        "group_curly_parentheses_lim" => {
            let target = at(&v, 3)?;
            let (dest, dir) = if matches!(target, Value::Tuple(_))
                || ctx
                    .host
                    .instance_of(&target, &Value::Class("tuple".into()))?
            {
                let parts = unpack(ctx, &target, 2)?;
                (parts[0].clone(), parts[1].clone())
            } else {
                (target, Value::str("+-"))
            };
            Value::Tuple(vec![at(&v, 1)?, dest, dir])
        }
        "limit" => {
            let parts = unpack(ctx, &at(&v, 2)?, 3)?;
            let dir = direction(ctx, &parts[2])?;
            let f = ctx.sympify_expr(&at(&v, -1)?)?;
            Value::Expr(ctx.core.limit_node(
                &f,
                &ctx.sympify_expr(&parts[0])?,
                &ctx.sympify_expr(&parts[1])?,
                &dir,
            )?)
        }
        "differential" => at(&v, 1)?,
        "derivative" => {
            super::calculus::derivative_new(ctx, at(&v, -1)?, vec![at(&v, 5)?], vec![], true)?
        }
        _ => unreachable!(),
    })
}
macro_rules! rules {($($id:ident,$name:literal;)*)=>{$(pub static $id:Op=Op::method(concat!("TransformToSymPyExpr.",$name),concat!("sympy.parsing.latex.lark.transformer.TransformToSymPyExpr.",$name),"TransformToSymPyExpr",&[pos("self",Ty::Any),pos("tokens",Ty::Any)],Ty::Any,rule).borrow_objects();)*};}
rules! {
NORMAL_INTEGRAL,"normal_integral";
GROUP_INT,"group_curly_parentheses_int";
SPECIAL_FRACTION,"special_fraction";
INTEGRAL_SPECIAL,"integral_with_special_fraction";
GROUP_SPECIAL,"group_curly_parentheses_special";
SUMMATION,"summation";
PRODUCT,"product";
LIMIT_DIR,"limit_dir_expr";
GROUP_LIMIT,"group_curly_parentheses_lim";
LIMIT,"limit";
DIFFERENTIAL,"differential";
DERIVATIVE,"derivative";
}
