//! Native function signatures: engine argument order is not source order.
//! The spellings are shared with native `str` (`bela_printing::native`).
use super::{boolean, code, generic, same};
use crate::{Ctx, Value, bind::run_op, ops::find};
use bela_assumptions_typed::{FunctionDeclaration, RegularityBound, RegularityLevel};
use bela_core::{Compound, Expr, Func, Node, Result};
use bela_printing::native::functions::{Keyword, spelling};
use bela_printing::py_str_repr;

pub(super) use bela_printing::native::functions::unary;

pub(super) fn declared_function(
    c: &Ctx<'_>,
    name: &str,
    d: &FunctionDeclaration,
) -> Result<String> {
    let mut fields = vec![py_str_repr(name)];
    if !matches!(d.domain.node(), Node::Compound(Compound::Reals, _)) {
        fields.push(format!("domain={}", code(c, &d.domain)?));
    }
    if !matches!(d.codomain.node(), Node::Compound(Compound::Complexes, _)) {
        fields.push(format!("codomain={}", code(c, &d.codomain)?));
    }
    let bounds = d.regularity.declared();
    if !matches!(bounds, [RegularityBound::Level(RegularityLevel::Smooth)]) {
        let bounds = bounds
            .iter()
            .map(|bound| match bound {
                RegularityBound::Level(level) => py_str_repr(level.name()),
                RegularityBound::ContinuousOrder(order) => order.to_string(),
            })
            .collect::<Vec<_>>()
            .join(", ");
        fields.push(format!("regularity=[{bounds}]"));
    }
    let f = &d.facts;
    for (key, value) in [
        ("symmetry", f.symmetry.map(|v| v.name())),
        ("monotonicity", f.monotonicity.map(|v| v.name())),
        ("convexity", f.convexity.map(|v| v.name())),
    ] {
        if let Some(value) = value {
            fields.push(format!("{key}={}", py_str_repr(value)));
        }
    }
    for (key, value) in [
        ("period", &f.period),
        ("antiperiod", &f.antiperiod),
        ("support", &f.support),
    ] {
        if let Some(value) = value {
            fields.push(format!("{key}={}", code(c, value)?));
        }
    }
    for (key, value) in [
        ("injective", f.injective),
        ("bounded", f.bounded),
        ("conjugate_symmetric", f.conjugate_symmetric),
    ] {
        if let Some(value) = value {
            fields.push(format!("{key}={}", boolean(value)));
        }
    }
    Ok(format!("Function({})", fields.join(", ")))
}

pub(super) fn function(c: &Ctx<'_>, e: &Expr, f: Func, args: &[Expr]) -> Result<String> {
    function_with(c, e, f, args, code)
}

pub(super) fn function_with(
    c: &Ctx<'_>,
    e: &Expr,
    f: Func,
    args: &[Expr],
    render: impl Fn(&Ctx<'_>, &Expr) -> Result<String>,
) -> Result<String> {
    if f == Func::Abs
        && let [x] = args
        && same(c.core.func(f, args), e)
    {
        return Ok(format!("abs(Expression({}))", render(c, x)?));
    }
    if let [x] = args
        && let Some(method) = match f {
            Func::Re => Some("real_part"),
            Func::Im => Some("imaginary_part"),
            _ => None,
        }
        && same(c.core.func(f, args), e)
    {
        return Ok(format!("Expression({}).{method}()", code(c, x)?));
    }
    let Some(spelled) = spelling(f, args) else {
        return generic(c, e);
    };
    let Some(op) = find(&format!("native.{}", spelled.name)) else {
        return generic(c, e);
    };
    let expr = |x: &Expr| Value::Expr(x.clone());
    let named: Vec<(&str, Value)> = spelled
        .keywords
        .iter()
        .map(|(name, value)| {
            let value = match value {
                Keyword::Expr(x) => expr(*x),
                Keyword::List(items) => Value::List(items.iter().map(expr).collect()),
                Keyword::Pair(l, r) => Value::Tuple(vec![expr(l), expr(r)]),
                Keyword::SplitLists(l, r) => Value::Tuple(vec![
                    Value::List(l.iter().map(expr).collect()),
                    Value::List(r.iter().map(expr).collect()),
                ]),
                Keyword::Bool(b) => Value::Bool(*b),
                Keyword::Text(text) => Value::str(*text),
            };
            (*name, value)
        })
        .collect();
    let values = spelled.positional.iter().map(|x| expr(*x)).collect();
    if !run_op(c, op, values, named).is_ok_and(|r| r.as_expr() == Some(e)) {
        return generic(c, e);
    }
    let mut fields = spelled
        .positional
        .iter()
        .map(|x| render(c, x))
        .collect::<Result<Vec<_>>>()?;
    for (name, value) in &spelled.keywords {
        let list = |items: &[Expr]| -> Result<String> {
            Ok(format!(
                "[{}]",
                items
                    .iter()
                    .map(|x| render(c, x))
                    .collect::<Result<Vec<_>>>()?
                    .join(", ")
            ))
        };
        let text = match value {
            Keyword::Bool(b) => boolean(*b).into(),
            Keyword::Text(text) => py_str_repr(*text),
            Keyword::Expr(x) => render(c, x)?,
            Keyword::List(items) => list(items)?,
            Keyword::Pair(l, r) => format!("({}, {})", render(c, l)?, render(c, r)?),
            Keyword::SplitLists(l, r) => format!("({}, {})", list(l)?, list(r)?),
        };
        fields.push(format!("{name}={text}"));
    }
    let prefix = if op.sympy.starts_with("sympy_bela.special.") {
        "sympy_bela.special."
    } else {
        ""
    };
    Ok(format!("{prefix}{}({})", spelled.name, fields.join(", ")))
}
