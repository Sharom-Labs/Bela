//! The functions of `sympy.codegen.fnodes` that build nodes: `dimension`,
//! `array`, `bind_C` and the calls of Fortran's intrinsics (`allocated`,
//! `lbound`, `ubound`, `shape`, `size`, `reshape`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::CodegenClass;
use super::token::{self, Arg, CgError, CgResult, Env};
use crate::Error;
use crate::expr::{Context, Expr};

fn value_error(m: impl Into<String>) -> CgError {
    CgError::Core(Error::InvalidArgument(m.into()))
}

fn attribute(ctx: &Context, name: &str, params: Vec<Expr>) -> Expr {
    ctx.codegen(
        CodegenClass::Attribute,
        vec![
            ctx.codegen_string(CodegenClass::String, name),
            ctx.tuple_(params),
        ],
    )
}

/// `dimension(*args)`: a `dimension` attribute with (up to 7) extents.
pub fn dimension(ctx: &Context, args: Vec<Arg>, env: &dyn Env) -> CgResult<Expr> {
    if args.len() > 7 {
        return Err(value_error(
            "Fortran only supports up to 7 dimensional arrays",
        ));
    }
    let mut params = vec![];
    for a in args.iter().cloned() {
        params.push(match a {
            Arg::Expr(e) if super::codegen_class(&e) == Some(CodegenClass::Extent) => e,
            Arg::Str(s) if s == ":" => ctx.codegen(CodegenClass::Extent, vec![]),
            Arg::Str(s) => ctx.codegen_string(CodegenClass::String, &s),
            Arg::Seq(items) => token::new(ctx, CodegenClass::Extent, items, vec![], env)?,
            Arg::Expr(e) => match env.iterate(&e)? {
                Some(items) => token::new(
                    ctx,
                    CodegenClass::Extent,
                    items.into_iter().map(Arg::Expr).collect(),
                    vec![],
                    env,
                )?,
                None => e,
            },
            a => token::sympify_arg(ctx, a, env)?,
        });
    }
    if args.is_empty() {
        return Err(value_error("Need at least one dimension"));
    }
    Ok(attribute(ctx, "dimension", params))
}

/// `array(symbol, dim, intent=None, *, attrs=(), value=None, type=None)`:
/// the `Variable` of a Fortran array.
#[allow(clippy::too_many_arguments)]
pub fn array(
    ctx: &Context,
    symbol: Arg,
    dim: Arg,
    intent: Arg,
    attrs: Vec<Arg>,
    value: Arg,
    ty: Arg,
    env: &dyn Env,
) -> CgResult<Expr> {
    let dim = match dim {
        Arg::Expr(e) if super::codegen_class(&e) == Some(CodegenClass::Attribute) => {
            let name = super::types::field(&e, "name").and_then(super::types::text);
            if name != Some("dimension") {
                return Err(value_error(format!(
                    "Got an unexpected Attribute argument as dim: {}",
                    crate::display::to_str(&e)
                )));
            }
            e
        }
        Arg::Seq(items) => dimension(ctx, items, env)?,
        Arg::Str(s) => dimension(
            ctx,
            s.chars().map(|c| Arg::Str(c.to_string())).collect(),
            env,
        )?,
        Arg::Expr(e) => match env.iterate(&e)? {
            Some(items) => dimension(ctx, items.into_iter().map(Arg::Expr).collect(), env)?,
            None => {
                return Err(CgError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    crate::order::class_name(&e)
                ))));
            }
        },
        _ => return Err(CgError::Core(Error::Type("object is not iterable".into()))),
    };
    let mut attrs = attrs;
    attrs.push(Arg::Expr(dim));
    match intent {
        Arg::None => {}
        Arg::Expr(e) => attrs.push(Arg::Expr(e)),
        Arg::Str(s) => {
            let name = match s.as_str() {
                "in" => "intent_in",
                "out" => "intent_out",
                "inout" => "intent_inout",
                _ => return Err(CgError::Core(Error::Key(s.clone()))),
            };
            attrs.push(Arg::Expr(attribute(ctx, name, vec![])));
        }
        _ => return Err(CgError::Core(Error::Key("intent".into()))),
    }
    let attrs = Arg::Seq(attrs);
    match ty {
        Arg::None => token::deduced(
            ctx,
            CodegenClass::Variable,
            symbol,
            value,
            Some(attrs),
            true,
            env,
        ),
        ty => token::new(
            ctx,
            CodegenClass::Variable,
            vec![symbol, ty],
            vec![("value".into(), value), ("attrs".into(), attrs)],
            env,
        ),
    }
}

/// `bind_C(name=None)`.
pub fn bind_c(ctx: &Context, name: Option<&str>) -> Expr {
    let params = match name {
        Some(n) if !n.is_empty() => vec![ctx.codegen_string(CodegenClass::String, n)],
        _ => vec![],
    };
    attribute(ctx, "bind_C", params)
}

/// `_printable(arg)`: a `str` as a `String`, else sympified.
fn printable(ctx: &Context, a: Arg, env: &dyn Env) -> CgResult<Expr> {
    match a {
        Arg::Str(s) => Ok(ctx.codegen_string(CodegenClass::String, &s)),
        Arg::Seq(items) => {
            let elements = token::sympify_arg(ctx, Arg::Seq(items), env)?;
            Ok(ctx.codegen(CodegenClass::ArrayConstructor, vec![elements]))
        }
        Arg::Expr(e) if matches!(e.node(), crate::Node::Compound(crate::Compound::Tuple, _)) => {
            Ok(ctx.codegen(CodegenClass::ArrayConstructor, vec![e]))
        }
        a => token::sympify_arg(ctx, a, env),
    }
}

/// A call of the intrinsic `name` (`allocated`, `lbound`, `ubound`,
/// `shape`, `size` or `reshape`): its first arguments, then those of the
/// optional ones given, keeping omissions before a later optional argument.
pub fn intrinsic(
    ctx: &Context,
    name: &str,
    required: Vec<Arg>,
    optional: Vec<Arg>,
    env: &dyn Env,
) -> CgResult<Expr> {
    let mut items = vec![];
    for a in required {
        items.push(printable(ctx, a, env)?);
    }
    let absent =
        |a: &Arg| matches!(a, Arg::None) || matches!(a, Arg::Expr(e) if token::is_none_token(e));
    let count = optional
        .iter()
        .rposition(|a| !absent(a))
        .map_or(0, |i| i + 1);
    for a in optional.into_iter().take(count) {
        items.push(printable(ctx, a, env)?);
    }
    Ok(ctx.codegen(
        CodegenClass::FunctionCall,
        vec![
            ctx.codegen_string(CodegenClass::String, name),
            ctx.tuple_(items),
        ],
    ))
}

#[cfg(test)]
#[path = "fnodes/tests.rs"]
mod tests;
