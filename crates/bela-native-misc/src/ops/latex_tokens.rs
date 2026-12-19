//! Lark token callbacks: symbol spelling and literal-number construction.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

fn slice(s: &str, start: usize, trim_end: bool) -> String {
    let chars: Vec<_> = s.chars().collect();
    let end = chars.len().saturating_sub(usize::from(trim_end));
    chars.get(start..end).unwrap_or(&[]).iter().collect()
}
fn token(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.op.short_name();
    if name == "CMD_INFTY" {
        return Ok(Value::Expr(ctx.core.special(bela_core::Special::Infinity)));
    }
    let value = a.value(1);
    let text = if name == "GREEK_SYMBOL_WITH_PRIMES" {
        let spelling = match &value {
            Value::Str(s) => s.to_string(),
            Value::RuntimeObject(o) if o.class == "lark.Token" => o
                .text
                .clone()
                .unwrap_or(ctx.host.to_str(&o.attribute("value")?)?),
            _ => ctx.host.str_arg(&value).ok_or_else(|| {
                Error::Type(format!(
                    "expected string or bytes-like object, got '{}'",
                    ctx.host.type_name(&value)
                ))
            })?,
        };
        slice(&spelling, 1, false).replace("var", "")
    } else {
        let spelling = ctx.host.to_str(&ctx.host.get_attr(&value, "value")?)?;
        let parts: Vec<_> = spelling.split('_').collect();
        let (base, sub) = match parts.as_slice() {
            [b, s] => (*b, *s),
            [_] => {
                return Err(Error::InvalidArgument(
                    "not enough values to unpack (expected 2, got 1)".into(),
                )
                .into());
            }
            _ => {
                return Err(Error::InvalidArgument(
                    "too many values to unpack (expected 2)".into(),
                )
                .into());
            }
        };
        let base = if name.starts_with("GREEK") {
            slice(base, 1, false).replace("var", "")
        } else {
            base.into()
        };
        let greek_sub = name.ends_with("GREEK_SUBSCRIPT");
        let mut sub = if sub.starts_with('{') {
            slice(sub, 1 + usize::from(greek_sub), true)
        } else {
            slice(sub, usize::from(greek_sub), false)
        };
        if greek_sub {
            sub = sub.replace("var", "");
        }
        format!("{base}_{{{sub}}}")
    };
    Ok(Value::Expr(ctx.core.symbol(&text)))
}
fn number(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let tokens = crate::context::readers::list(ctx, &a.value(1))?;
    let first = tokens
        .first()
        .ok_or_else(|| Error::Index("list index out of range".into()))?;
    let kind = ctx.host.get_attr(first, "type")?;
    if ctx.host.to_str(&kind)? == "CMD_IMAGINARY_UNIT" {
        return Ok(Value::Expr(
            ctx.core.special(bela_core::Special::ImaginaryUnit),
        ));
    }
    let text = ctx.host.to_str(first)?;
    if !text.contains('.') {
        return Ok(Value::Expr(
            ctx.core.integer(ctx.host.int(&Value::str(&text))?),
        ));
    }
    // Float's default decimal precision is at least 15 significant digits.
    // Its parser lives in the engine's arbitrary-precision numeric backend.
    let mantissa = text.split(['e', 'E']).next().unwrap_or("");
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let precision = bela_core::dps_to_prec(digits.trim_start_matches('0').len().max(15) as i64);
    use bela_core::bela_mp::{Rnd, mpf};
    let value = mpf::from_str(&text, precision, Rnd::Nearest)
        .map_err(|_| Error::InvalidArgument(format!("string-float not recognized: {text}")))?;
    Ok(Value::Expr(ctx.core.float_mpf(value, precision, false)))
}
macro_rules! tokens {
    ($($id:ident,$name:literal;)*) => {
        $(pub static $id: Op = Op::method(concat!("TransformToSymPyExpr.",$name),concat!("sympy.parsing.latex.lark.transformer.TransformToSymPyExpr.",$name),"TransformToSymPyExpr",&[pos("self",Ty::Any),pos("tokens",Ty::Any)],Ty::Any,token);)*
    }
}
tokens! {
    CMD_INFTY,"CMD_INFTY";
    GREEK_PRIMES,"GREEK_SYMBOL_WITH_PRIMES";
    LATIN_LATIN,"LATIN_SYMBOL_WITH_LATIN_SUBSCRIPT";
    GREEK_LATIN,"GREEK_SYMBOL_WITH_LATIN_SUBSCRIPT";
    LATIN_GREEK,"LATIN_SYMBOL_WITH_GREEK_SUBSCRIPT";
    GREEK_GREEK,"GREEK_SYMBOL_WITH_GREEK_SUBSCRIPT";
}
pub static NUMBER: Op = Op::method(
    "TransformToSymPyExpr.number",
    "sympy.parsing.latex.lark.transformer.TransformToSymPyExpr.number",
    "TransformToSymPyExpr",
    &[pos("self", Ty::Any), pos("tokens", Ty::Any)],
    Ty::Any,
    number,
);
