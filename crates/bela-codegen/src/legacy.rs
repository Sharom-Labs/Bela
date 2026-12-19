//! Legacy binding entry points, implemented once for all runtimes.
use crate::{Arg, CgError, CgResult, CodegenClass, Env, block, codegen_class, token, types};
use bela_core::{Context, Error, Expr};

pub fn type_property(c: &Context, ty: &Expr, name: &str) -> CgResult<Expr> {
    match name {
        "max_exponent" => types::max_exponent(c, ty),
        "min_exponent" => types::min_exponent(c, ty),
        "max"
            if codegen_class(ty)
                .is_some_and(|class| class.is_subclass(CodegenClass::SizedIntType)) =>
        {
            types::int_max(c, ty)
        }
        "min" => types::int_min(c, ty),
        "max" => types::float_max(c, ty),
        "tiny" => types::tiny(c, ty),
        "eps" => types::eps(c, ty),
        "dig" => types::dig(c, ty),
        "decimal_dig" => types::decimal_dig(c, ty),
        _ => Err(Error::InvalidArgument(format!("no type property {name}")).into()),
    }
}
pub fn block_free_symbols(c: &Context, value: &Expr) -> Vec<Expr> {
    let lhs = block::assignments(value.args())
        .into_iter()
        .map(|pair| pair.0)
        .collect::<Vec<_>>();
    c.free_symbols(value)
        .into_iter()
        .filter(|symbol| !lhs.contains(symbol))
        .collect()
}
pub fn pointer_symbol(value: &Expr) -> bela_core::Result<Expr> {
    types::field(value, "symbol")
        .cloned()
        .ok_or_else(|| Error::Type("not a Pointer".into()))
}
pub fn pointer_element(c: &Context, symbol: Expr, key: Arg, env: &dyn Env) -> CgResult<Expr> {
    let new = |key: Arg| {
        token::new(
            c,
            CodegenClass::Element,
            vec![Arg::Expr(symbol.clone()), key],
            vec![],
            env,
        )
    };
    match new(key.clone()) {
        Err(CgError::Core(Error::Type(_) | Error::RelationalTruth(_))) => new(Arg::Seq(vec![key])),
        result => result,
    }
}

fn spaces(level: i64) -> String {
    " ".repeat(level.max(0) as usize)
}
pub fn repr_block(name: &str, level: i64, parts: &[String]) -> String {
    format!(
        "{}{name}(\n{}{}\n{})",
        spaces(level - 4),
        spaces(level),
        parts.join(&format!(",\n{}", spaces(level))),
        spaces(level - 4)
    )
}
pub fn repr_tuple(parts: &[String], joiner: &str, level: i64, indented: bool) -> String {
    let joined = parts.join(joiner);
    if indented {
        format!("(\n{}{joined},\n{})", spaces(level), spaces(level - 4))
    } else if parts.len() == 1 {
        format!("({joined},)")
    } else {
        format!("({joined})")
    }
}
pub fn repr_field(index: usize, name: &str, value: &str) -> String {
    if index == 0 {
        value.trim_start().to_string()
    } else {
        format!("{name}={}", value.trim_start())
    }
}
pub fn repr_token(name: &str, parts: &[String], joiner: &str) -> String {
    format!("{name}({})", parts.join(joiner))
}

/// Offset of a user token field in Basic's argument/hidden-string layout.
pub fn user_field_index(fields: &[String], hidden: &[String], name: &str) -> Option<(usize, bool)> {
    let position = fields.iter().position(|field| field == name)?;
    if let Some(index) = hidden.iter().position(|field| field == name) {
        Some((
            fields
                .iter()
                .filter(|field| !hidden.contains(field))
                .count()
                + index,
            true,
        ))
    } else {
        Some((
            fields[..position]
                .iter()
                .filter(|field| !hidden.contains(field))
                .count(),
            false,
        ))
    }
}
/// Text constructors do not enter the fallible Env or consume its pending
/// callback exception. The binding preserves that distinction when projecting.
pub enum FieldConstruction {
    Text(bela_core::Result<String>),
    Expr(CgResult<Expr>),
}
pub fn construct_field(
    c: &Context,
    class: CodegenClass,
    index: usize,
    arg: Arg,
    env: &dyn Env,
) -> bela_core::Result<FieldConstruction> {
    let field = crate::fields::fields(class)
        .get(index)
        .ok_or_else(|| Error::InvalidArgument("unknown codegen field index".into()))?;
    Ok(if field.ctor == crate::fields::Ctor::Text {
        FieldConstruction::Text(match arg {
            Arg::Str(text) => Ok(text),
            _ => Err(Error::Type("Argument text is not a string type.".into())),
        })
    } else {
        FieldConstruction::Expr(token::construct_field(c, class, field, arg, env))
    })
}
