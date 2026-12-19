//! Pretty symbology's public functions, shared by Python and C.
use crate::object::{attr, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_printing::pretty::symbology::{self as sym, XObj, slim_pr2 as checked, tables, text};

fn string(c: &Ctx<'_>, a: &Args, i: usize) -> Result<String> {
    c.string(&a.value(i), a.op.params[i].name)
}

fn optional_string(c: &Ctx<'_>, value: &Value) -> Result<Option<String>> {
    if super::slim_pr2_settings::nil(c, &value) { Ok(None) } else { c.string(value, "default").map(Some) }
}

fn unicode(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    Ok(Value::Bool(if super::slim_pr2_settings::nil(c, &value) {
        sym::use_unicode()
    } else {
        sym::set_use_unicode(c.truthy(&value)?)
    }))
}

fn try_unicode(c: &Ctx<'_>, _: &Args) -> Result<Value> {
    let stdout = c.host.module_value("sys", "stdout", Value::None)?;
    let encoding = match attr::get(c, &stdout, "encoding") {
        Ok(value) if !super::slim_pr2_settings::nil(c, &value) => value,
        Ok(_) => return Ok(Value::None),
        Err(error) if c.host.is_attribute_error(&error) => return Ok(Value::None),
        Err(error) => return Err(error),
    };
    let probe = Value::str(&checked::encoding_probe());
    match attr::call(c, &probe, "encode", vec![encoding]) {
        Ok(_) => { sym::set_use_unicode(true); }
        Err(error) => {
            let class = Value::Class("builtins.UnicodeEncodeError".into());
            if !c.host.exception_matches(&error, &class)? {
                return Err(error);
            }
        }
    }
    Ok(Value::None)
}

fn xobj(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(match checked::xobj(&string(c, a, 0)?, a.int(c, 1)?)? {
        XObj::One(text) => Value::str(text),
        XObj::Pieces(parts) => Value::List(parts.into_iter().map(Value::str).collect()),
    })
}
fn vobj(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&checked::vobj(&string(c, a, 0)?, a.int(c, 1)?)?))
}
fn hobj(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&checked::hobj(&string(c, a, 0)?, a.int(c, 1)?)?))
}
fn xsym(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(checked::xsym(&string(c, a, 0)?)?))
}
fn atom(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = string(c, a, 0)?;
    let default = optional_string(c, &a.value(1))?;
    let printer = a.value(2);
    let j = if super::slim_pr2_settings::nil(c, &printer) {
        false
    } else {
        let settings = attr::get(c, &printer, "_settings")?;
        let unit = slot::get_item(c, &settings, &Value::str("imaginary_unit"))?;
        c.string_value(&unit).is_some_and(|unit| unit == "j")
    };
    Ok(Value::str(&checked::pretty_atom(&name, default.as_deref(), j)?))
}
fn symbol(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&sym::pretty_symbol(
        &string(c, a, 0)?, c.host.strict_bool(&a.value(1), "bold_name")?,
    )))
}
fn annotated(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (size, top, bottom, add, picture) = checked::annotated(&string(c, a, 0)?)?;
    Ok(Value::Tuple(vec![Value::int(size), Value::int(top), Value::int(bottom), Value::int(add), Value::str(picture)]))
}
fn combining(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(checked::is_combining(&string(c, a, 0)?)?))
}
fn accent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&text::center_accent(&string(c, a, 0)?, &string(c, a, 1)?)))
}
fn width(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::int(text::line_width(&string(c, a, 0)?) as i64))
}
fn subscript(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let items = iter::items(c, &a.value(0))?;
    // Extraction is eager, including after an item without a subscript.
    let items = items.iter().map(|v| c.string(v, "subscript")).collect::<Result<Vec<_>>>()?;
    Ok(Value::Bool(sym::is_subscriptable_in_unicode(items.iter().map(String::as_str))))
}
fn pad(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (left, right) = checked::center_pad(a.int(c, 0)?, a.int(c, 1)?, &string(c, a, 2)?)?;
    Ok(Value::Tuple(vec![Value::str(&left), Value::str(&right)]))
}
fn center(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&checked::center(&string(c, a, 0)?, a.int(c, 1)?, &string(c, a, 2)?)?))
}
fn modify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&checked::modify(&string(c, a, 0)?, &string(c, a, 1)?)?))
}

fn dict(pairs: &[(&str, &str)]) -> Value {
    Value::Dict(pairs.iter().map(|(k, v)| (Value::str(k), Value::str(v))).collect())
}
fn table_values(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    let bold = Value::Dict(('a'..='z').chain('A'..='Z').map(|ch| {
        (Value::str(&ch.to_string()), tables::bold(ch).map(|c| Value::str(&c.to_string())).unwrap_or(Value::None))
    }).collect());
    let greek_bold = Value::Dict(tables::GREEK.iter().map(|(k, _)| {
        (Value::str(k), tables::greek_bold(k).map(Value::str).unwrap_or(Value::None))
    }).collect());
    let roots = Value::Dict(tables::ROOT.iter().map(|(n, s)| (Value::int(i64::from(*n)), Value::str(s))).collect());
    let fractions = Value::Dict(tables::FRAC.iter().map(|((p, q), s)| {
        (Value::Tuple(vec![Value::int(i64::from(*p)), Value::int(i64::from(*q))]), Value::str(s))
    }).collect());
    let symbols = Value::Dict(tables::XSYM.iter().map(|(k, (a, u))| {
        (Value::str(k), Value::Tuple(vec![Value::str(a), Value::str(u)]))
    }).collect());
    Ok(Value::Tuple(vec![
        dict(tables::GREEK), bold, greek_bold, dict(tables::SUB), dict(tables::SUP),
        dict(tables::ATOMS), roots, fractions, symbols,
        Value::List(sym::symbol::modifier_names().iter().map(|name| Value::str(name)).collect()),
    ]))
}

macro_rules! op {
    ($id:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $id: Op = Op::function(
            concat!("slim_pr2.pretty.", $name),
            concat!("sympy.printing.pretty.pretty_symbology.", $name),
            $params, Ty::Any, $kernel,
        ).borrow_objects();
    };
}
op!(UNICODE, "pretty_use_unicode", &[opt("flag", Ty::Any, Lit::None)], unicode);
op!(TRY_UNICODE, "pretty_try_use_unicode", &[], try_unicode);
op!(XOBJ, "xobj", &[pos("symb", Ty::Str), pos("length", Ty::Int)], xobj);
op!(VOBJ, "vobj", &[pos("symb", Ty::Str), pos("height", Ty::Int)], vobj);
op!(HOBJ, "hobj", &[pos("symb", Ty::Str), pos("width", Ty::Int)], hobj);
op!(XSYM, "xsym", &[pos("sym", Ty::Str)], xsym);
op!(ATOM, "pretty_atom", &[pos("atom_name", Ty::Str), opt("default", Ty::Str, Lit::None), opt("printer", Ty::Any, Lit::None)], atom);
op!(SYMBOL, "pretty_symbol", &[pos("symb_name", Ty::Str), opt("bold_name", Ty::Any, Lit::Bool(false))], symbol);
op!(ANNOTATED, "annotated", &[pos("letter", Ty::Str)], annotated);
op!(COMBINING, "is_combining", &[pos("s", Ty::Str)], combining);
op!(ACCENT, "center_accent", &[pos("string", Ty::Str), pos("accent", Ty::Str)], accent);
op!(WIDTH, "line_width", &[pos("line", Ty::Str)], width);
op!(SUBSCRIPT, "is_subscriptable_in_unicode", &[pos("subscript", Ty::Any)], subscript);
op!(PAD, "center_pad", &[pos("wstring", Ty::Int), pos("wtarget", Ty::Int), opt("fillchar", Ty::Str, Lit::Str(" "))], pad);
op!(CENTER, "center", &[pos("string", Ty::Str), pos("width", Ty::Int), opt("fillchar", Ty::Str, Lit::Str(" "))], center);
pub static MODIFY: Op = Op::function("slim_pr2.pretty._pretty_modify", "sympy_bela._runtime.slim_pr2_pretty_modify",
    &[pos("name", Ty::Str), pos("s", Ty::Str)], Ty::Any, modify).borrow_objects();
pub static TABLES: Op = Op::function("slim_pr2.pretty._pretty_tables", "sympy_bela._runtime.slim_pr2_pretty_tables",
    &[], Ty::Any, table_values).borrow_objects();

crate::register_ops! {
    UNICODE, TRY_UNICODE, XOBJ, VOBJ, HOBJ, XSYM, ATOM, SYMBOL, ANNOTATED,
    COMBINING, ACCENT, WIDTH, SUBSCRIPT, PAD, CENTER, MODIFY, TABLES,
}
