//! LaTeX helper policies and callbacks through the shared operation table.
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, NativeError, Result, Value};
use bela_printing::latex::{slim_pr2 as helpers, symbols};

fn string(c: &Ctx<'_>, a: &Args, i: usize) -> Result<String> {
    c.string(&a.value(i), a.op.params[i].name)
}

fn printed(c: &Ctx<'_>, value: &Value) -> Result<String> {
    match c.string_value(value) {
        Some(text) => Ok(text),
        None => c.host.to_str(value),
    }
}

fn translate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&symbols::translate(&string(c, a, 0)?)))
}
fn modify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&helpers::modify(&string(c, a, 0)?, &string(c, a, 1)?)?))
}
fn needs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // PyO3 extracted these scalar arguments before require(expr).
    let name = string(c, a, 0)?;
    let first = c.host.strict_bool(&a.value(2), "first")?;
    let last = c.host.strict_bool(&a.value(3), "last")?;
    let expression = a.basic(c, 1)?;
    Ok(Value::Bool(helpers::needs(&name, &expression, first, last)?))
}
fn tables(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    let strings = |items: &[&str]| Value::List(items.iter().map(|s| Value::str(s)).collect());
    Ok(Value::Tuple(vec![
        strings(symbols::ACCEPTED_LATEX_FUNCTIONS),
        strings(symbols::GREEK_LETTERS),
        Value::Dict(symbols::TEX_GREEK_DICTIONARY.iter().map(|(k, v)| {
            (Value::str(k), Value::str(v))
        }).collect()),
        strings(symbols::OTHER_SYMBOLS),
        Value::List(symbols::MODIFIERS.iter().map(|entry| Value::str(entry.0)).collect()),
    ]))
}
fn multiline(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let count = a.int(c, 3)?;
    let environment = string(c, a, 4)?;
    let dots = c.host.strict_bool(&a.value(5), "use_dots")?;
    let lhs = a.basic(c, 1)?;
    let rhs = a.basic(c, 2)?;
    let printer = a.value(0);
    let text = bela_printing::latex::multiline::multiline_latex(
        &lhs, &rhs, count, &environment, dots,
        &mut |expression| {
            attr::call(c, &printer, "doprint", vec![Value::Expr(expression.clone())])
                .and_then(|result| printed(c, &result))
                .map_err(NativeError::into_core)
        },
    )?;
    Ok(Value::str(&text))
}

pub static TRANSLATE: Op = Op::function(
    "slim_pr2.latex.translate", "sympy.printing.latex.translate",
    &[pos("s", Ty::Str)], Ty::Any, translate,
).borrow_objects();
pub static MODIFY: Op = Op::function(
    "slim_pr2.latex._latex_modify", "sympy_bela._runtime.slim_pr2_latex__latex_modify",
    &[pos("name", Ty::Str), pos("s", Ty::Str)], Ty::Any, modify,
).borrow_objects();
pub static TABLES: Op = Op::function(
    "slim_pr2.latex._latex_tables", "sympy_bela._runtime.slim_pr2_latex__latex_tables",
    &[], Ty::Any, tables,
);
pub static NEEDS: Op = Op::function(
    "slim_pr2.latex._latex_needs", "sympy_bela._runtime.slim_pr2_latex__latex_needs",
    &[pos("name", Ty::Str), pos("expr", Ty::Basic),
      opt("first", Ty::Any, Lit::Bool(false)), opt("last", Ty::Any, Lit::Bool(false))],
    Ty::Any, needs,
).borrow_objects();
pub static MULTILINE: Op = Op::function(
    "slim_pr2.latex._multiline_latex", "sympy_bela._runtime.slim_pr2_latex__multiline_latex",
    &[pos("printer", Ty::Any), pos("lhs", Ty::Basic), pos("rhs", Ty::Basic),
      pos("terms_per_line", Ty::Int), pos("environment", Ty::Str), pos("use_dots", Ty::Any)],
    Ty::Any, multiline,
).borrow_objects();

crate::register_ops! { TRANSLATE, MODIFY, TABLES, NEEDS, MULTILINE, DECORATE, PAREN, NAME }

fn setting(c: &Ctx<'_>, p: &Value, key: &str) -> Result<Value> {
    let settings = attr::get(c, p, "_settings")?;
    super::slim_pr2_settings::plain(c, attr::call(c, &settings, "get", vec![Value::str(key)])?)
}
fn decorate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(0);
    let tex = string(c, a, 1)?;
    let mode = c.string_value(&setting(c, &p, "mode")?);
    let text = match mode.as_deref() {
        Some("plain") => tex,
        Some("inline") => format!("${tex}$"),
        _ if c.truthy(&setting(c, &p, "itex")?)? => format!("$${tex}$$"),
        Some(env) => format!("\\begin{{{env}}}{tex}\\end{{{env}}}"),
        None => format!("\\begin{{None}}{tex}\\end{{None}}"),
    };
    Ok(Value::str(&text))
}
fn parenthesize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(0);
    let item = a.value(1);
    let level = a.value(2);
    let negative = c.host.strict_bool(&a.value(3), "is_neg")?;
    let strict = c.host.strict_bool(&a.value(4), "strict")?;
    let op = &super::printing_metadata_tier3::PRECEDENCE_TRADITIONAL;
    let args = crate::bind(op, vec![item.clone()], Vec::<(String, Value)>::new())?;
    let precedence = op.run(c, &args)?;
    let text = printed(c, &attr::call(c, &p, "_print", vec![item])?)?;
    let parens = (negative && strict) || c.host.compare("<", &precedence, &level)?
        || (!strict && c.host.compare("<=", &precedence, &level)?);
    Ok(Value::str(&if parens { format!("\\left({text}\\right)") } else { text }))
}
fn name_helper(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let kind = string(c, a, 0)?;
    let p = a.value(1);
    let value = a.value(2);
    if kind == "split" && c.string_value(&value).is_none() {
        return Ok(Value::Tuple(vec![value, Value::List(vec![]), Value::List(vec![])]));
    }
    let text = c.string(&value, "string")?;
    if kind == "super" {
        if !text.contains('^') { return Ok(Value::str(&text)); }
        let enabled = c.truthy(&setting(c, &p, "parenthesize_super")?)?;
        return Ok(Value::str(&if enabled { format!("\\left({text}\\right)") } else { format!("{{{text}}}") }));
    }
    let style = if kind == "deal" { string(c, a, 3)? } else { String::new() };
    let split = c.truthy(&setting(c, &p, "disable_split_super_sub")?)?;
    Ok(match kind.as_str() {
        "split" => {
            let (name, supers, subs) = symbols::split_name(&text, split);
            Value::Tuple(vec![Value::str(&name), Value::List(supers.iter().map(|text| Value::str(text)).collect()), Value::List(subs.iter().map(|text| Value::str(text)).collect())])
        }
        "deal" => Value::str(&symbols::deal_with_super_sub(&text, style == "bold", split)),
        "function" => Value::str(&symbols::function_name(&text, split)),
        _ => return Err(bela_core::Error::InvalidArgument(format!("unknown LaTeX helper '{kind}'")).into()),
    })
}
pub static DECORATE: Op = Op::function("slim_pr2.latex.decorate", "sympy_bela._runtime.slim_pr2_latex_decorate", &[pos("printer", Ty::Any), pos("tex", Ty::Any)], Ty::Any, decorate).borrow_objects();
pub static PAREN: Op = Op::function("slim_pr2.latex.parenthesize", "sympy_bela._runtime.slim_pr2_latex_parenthesize", &[
    pos("printer", Ty::Any), pos("item", Ty::Any), pos("level", Ty::Any), opt("is_neg", Ty::Any, Lit::Bool(false)), opt("strict", Ty::Any, Lit::Bool(false)),
], Ty::Any, parenthesize).borrow_objects();
pub static NAME: Op = Op::function("slim_pr2.latex.name_helper", "sympy_bela._runtime.slim_pr2_latex_name_helper", &[
    pos("kind", Ty::Any), pos("printer", Ty::Any), pos("string", Ty::Any), opt("style", Ty::Any, Lit::Str("plain")),
], Ty::Any, name_helper).borrow_objects();
