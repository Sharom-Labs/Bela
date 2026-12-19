//! Pretty-picture transport and host-object operations. The codec snapshots
//! engine Pict values, never interpreter properties or a Python layout method.
use std::sync::Arc;
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::runtime_object::RuntimeObject;
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_printing::pretty::{Pict, seq_layout};

pub const CLASS: &str = "sympy_bela.printing.pretty.stringpict._PictBase";

pub fn encode(pict: &Pict) -> Value {
    Value::RuntimeObject(Arc::new(RuntimeObject {
        class: CLASS.into(),
        fields: vec![
            ("s".into(), Value::str(&pict.s)),
            ("picture".into(), Value::List(pict.picture.iter().map(|text| Value::str(text)).collect())),
            ("baseline".into(), Value::int(pict.baseline)),
            ("binding".into(), pict.binding.map(Value::int).unwrap_or(Value::None)),
            ("func".into(), match &pict.func {
                Some(pair) => Value::Tuple(vec![encode(&pair.0), encode(&pair.1)]),
                None => Value::None,
            }),
        ],
        text: None,
        original: None,
    }))
}
pub fn decode(c: &Ctx<'_>, record: &RuntimeObject) -> Result<Pict> {
    let lines = iter::items(c, &record.attribute("picture")?)?.iter()
        .map(|line| c.string(line, "picture")).collect::<Result<_>>()?;
    let binding = record.attribute("binding")?;
    let func = record.attribute("func")?;
    Ok(Pict {
        s: c.string(&record.attribute("s")?, "s")?,
        picture: lines,
        baseline: c.index(&record.attribute("baseline")?, "baseline")?,
        binding: if super::slim_pr2_settings::nil(c, &binding) { None } else { Some(c.index(&binding, "binding")?) },
        func: if super::slim_pr2_settings::nil(c, &func) { None } else {
            Some(Box::new((
                from_value(c, &slot::get_item(c, &func, &Value::int(0))?)?,
                from_value(c, &slot::get_item(c, &func, &Value::int(1))?)?,
            )))
        },
    })
}
pub fn from_value(c: &Ctx<'_>, value: &Value) -> Result<Pict> {
    if let Some(record) = c.host.object_snapshot(value, CLASS)? { return decode(c, &record); }
    if let Some(text) = c.string_value(value) { return Ok(Pict::new(&text, 0)); }
    let class = c.host.class_of(value)?;
    let name = c.host.to_str(&attr::get(c, &class, "__name__")?)?;
    Err(Error::Type(format!("expected a stringPict, got {name}")).into())
}
pub fn print(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<Pict> {
    from_value(c, &attr::call(c, printer, "_print", vec![value.clone()])?)
}
fn next(c: &Ctx<'_>, it: &Value) -> Result<Option<Value>> {
    match it {
        Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)(),
        _ => c.host.next_object(it),
    }
}
fn join(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let delimiter = from_value(c, &a.value(0))?;
    let input = iter::of(c, &a.value(1))?;
    let mut out: Option<Pict> = None;
    while let Some(value) = next(c, &input)? {
        let value = from_value(c, &value)?;
        out = Some(match out {
            None => value,
            Some(previous) => {
                let previous = Pict::laid_atom(previous.right1(&delimiter));
                Pict::laid_atom(previous.right1(&value))
            }
        });
    }
    Ok(encode(&out.unwrap_or_else(|| Pict::atom(""))))
}
fn sequence(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let printer = a.value(0);
    let left = if super::slim_pr2_settings::nil(c, &a.value(2)) { None } else { Some(c.string(&a.value(2), "left")?) };
    let right = if super::slim_pr2_settings::nil(c, &a.value(3)) { None } else { Some(c.string(&a.value(3), "right")?) };
    let delimiter = c.string(&a.value(4), "delimiter")?;
    let parenthesize = a.value(5);
    let nougly = c.host.strict_bool(&a.value(6), "ifascii_nougly")?;
    let iterator = iter::of(c, &a.value(1))?;
    let mut forms = Vec::new();
    while let Some(value) = next(c, &iterator)? {
        let mut form = print(c, &printer, &value)?;
        if !super::slim_pr2_settings::nil(c, &parenthesize) && c.truthy(&c.call_value(&parenthesize, vec![value])?)? {
            form = Pict::laid_atom(form.parens());
        }
        forms.push(form);
    }
    Ok(encode(&seq_layout(&forms, left.as_deref(), right.as_deref(), &delimiter, nougly)))
}
fn vector(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let mut out: Option<Pict> = None;
    while let Some(value) = next(c, &iterator)? {
        let value = from_value(c, &value)?;
        out = Some(match out {
            None => value,
            Some(previous) => {
                let previous = Pict::laid_atom(previous.right1(", "));
                Pict::laid_atom(previous.right1(&value))
            }
        });
    }
    Ok(encode(&out.unwrap_or_else(|| Pict::new(" ", 0))))
}
use crate::op::{Lit, opt};
pub static JOIN: Op = Op::function("slim_pr2.pretty.join", "sympy_bela._runtime.slim_pr2_pretty_join", &[pos("delimiter", Ty::Any), pos("args", Ty::Any)], Ty::Any, join).borrow_objects();
pub static VECTOR: Op = Op::function("slim_pr2.pretty.vector", "sympy_bela._runtime.slim_pr2_pretty_vector", &[pos("v", Ty::Any)], Ty::Any, vector).borrow_objects();
pub static SEQUENCE: Op = Op::function("slim_pr2.pretty.sequence", "sympy_bela._runtime.slim_pr2_pretty_sequence", &[
    pos("printer", Ty::Any), pos("items", Ty::Any), opt("left", Ty::Any, Lit::None), opt("right", Ty::Any, Lit::None),
    opt("delimiter", Ty::Any, Lit::Str(", ")), opt("parenthesize", Ty::Any, Lit::None), opt("ifascii_nougly", Ty::Any, Lit::Bool(true)),
], Ty::Any, sequence).borrow_objects();
crate::register_ops!(JOIN, VECTOR, SEQUENCE, PICTURE, RENDER, VSEPARATOR, HELPER_FUNCTION, ADD, MUL, DIV, POW, APPLY);

fn picture(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let text = c.string(&a.value(0), "s")?;
    let baseline = a.int(c, 1)?;
    let binding = a.value(2);
    let mut pict = Pict::new(&text, baseline);
    pict.binding = if super::slim_pr2_settings::nil(c, &binding) { None } else { Some(c.index(&binding, "binding")?) };
    Ok(encode(&pict))
}
fn render(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_printing::pretty::{Render, symbology};
    let pict = from_value(c, &a.value(0))?;
    let kwargs = a.value(1);
    let get = |key: &str| -> Result<Value> {
        if super::slim_pr2_settings::nil(c, &kwargs) { return Err(Error::Key(key.into()).into()); }
        slot::get_item(c, &kwargs, &Value::str(key))
    };
    let wrap = match c.host.global_wrap_line()? {
        Some(wrap) => wrap,
        None => {
            let value = get("wrap_line")?;
            // Only the singleton False disables wrapping, not another falsy value.
            !c.host.same_object(&value, &Value::Bool(false))
        }
    };
    if !wrap { return Ok(Value::str(&pict.joined())); }
    let columns = get("num_columns")?;
    let columns = if super::slim_pr2_settings::nil(c, &columns) { c.host.terminal_width()? } else { super::slim_pr2_settings::index_value(c, &columns)? };
    let unicode = c.truthy(&get("use_unicode")?)? || symbology::use_unicode();
    Ok(Value::str(&pict.render(Render { wrap, columns, unicode })))
}
pub static PICTURE: Op = Op::function("slim_pr2.pretty.picture", "sympy_bela._runtime.slim_pr2_pretty_picture", &[
    pos("s", Ty::Any), opt("baseline", Ty::Any, Lit::Int(0)), opt("binding", Ty::Any, Lit::None),
], Ty::Any, picture).borrow_objects();
pub static RENDER: Op = Op::function("slim_pr2.pretty.render", "sympy_bela._runtime.slim_pr2_pretty_render", &[
    pos("picture", Ty::Any), opt("kwargs", Ty::Any, Lit::None),
], Ty::Any, render).borrow_objects();

fn run_sequence(c: &Ctx<'_>, printer: Value, items: Value, left: Value, right: Value, delimiter: Value) -> Result<Pict> {
    let args = crate::bind(&SEQUENCE, vec![printer, items, left, right, delimiter], Vec::<(String, Value)>::new())?;
    from_value(c, &SEQUENCE.run(c, &args)?)
}
fn vseparator(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(0);
    let p1 = a.value(1);
    let p2 = a.value(2);
    let left = a.value(3);
    let right = a.value(4);
    if !super::slim_pr2_settings::nil(c, &left) { c.string(&left, "left")?; }
    if !super::slim_pr2_settings::nil(c, &right) { c.string(&right, "right")?; }
    let delimiter = c.string(&a.value(5), "delimiter")?;
    let nougly = c.host.strict_bool(&a.value(6), "ifascii_nougly")?;
    let unicode = || -> Result<bool> {
        let setting = attr::get(c, &p, "_settings")?;
        let flag = crate::object::base::call_on_class(c, crate::object::base::Base::Named("builtins", "dict"), "get", vec![setting.clone(), Value::str("use_unicode")], vec![])?;
        Ok(c.truthy(&flag)? || bela_printing::pretty::symbology::use_unicode())
    };
    if nougly && !unicode()? {
        return Ok(encode(&run_sequence(c, p, Value::Tuple(vec![p1, Value::str("|"), p2]), left, right, Value::str(&delimiter))?));
    }
    let tmp = run_sequence(c, p.clone(), Value::Tuple(vec![p1.clone(), p2.clone()]), left.clone(), right.clone(), Value::str(&delimiter))?;
    let bar = bela_printing::pretty::symbology::vobj("|", tmp.height()).unwrap_or_default();
    let bar = encode(&Pict::new(&bar, tmp.baseline));
    Ok(encode(&run_sequence(c, p, Value::Tuple(vec![p1, bar, p2]), left, right, Value::str(&delimiter))?))
}
fn helper_function(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(0);
    let func = a.value(1);
    let mut values = a.value(2);
    let sort = c.host.strict_bool(&a.value(3), "sort")?;
    let func_name = a.value(4);
    let func_name = if super::slim_pr2_settings::nil(c, &func_name) { None } else { Some(c.string(&func_name, "func_name")?) };
    let delimiter = c.string(&a.value(5), "delimiter")?;
    let elementwise = c.host.strict_bool(&a.value(6), "elementwise")?;
    let left = c.string(&a.value(7), "left")?;
    let right = c.string(&a.value(8), "right")?;
    if sort {
        let key = c.host.module_value("sympy_bela.core.sorting", "default_sort_key", Value::None)?;
        let sorted = c.host.module_value("builtins", "sorted", Value::None)?;
        values = c.host.call_object_kw(&sorted, vec![values], vec![("key".into(), key)])?;
    }
    let name = match func_name.filter(|name| !name.is_empty()) {
        Some(name) => Some(name),
        None => match attr::get(c, &func, "__name__") {
            Ok(value) => Some(c.host.to_str(&value)?),
            Err(error) if c.host.is_attribute_error(&error) => None,
            Err(error) => return Err(error),
        },
    };
    let mut f = match name {
        Some(name) => {
            let class = c.host.module_value("sympy_bela.sympy", "Symbol", Value::Class("Symbol".into()))?;
            let symbol = c.call_value(&class, vec![Value::str(&name)])?;
            print(c, &p, &symbol)?
        }
        None => Pict::laid_atom(print(c, &p, &func)?.parens()),
    };
    if elementwise {
        let settings = attr::get(c, &p, "_settings")?;
        let flag = crate::object::base::call_on_class(c, crate::object::base::Base::Named("builtins", "dict"), "get", vec![settings, Value::str("use_unicode")], vec![])?;
        let unicode = c.truthy(&flag)? || bela_printing::pretty::symbology::use_unicode();
        let circle = print(c, &p, &Value::str(if unicode { "˳" } else { "." }))?;
        f = Pict::laid(f.right1(&circle));
    }
    let arguments = run_sequence(c, p, values, Value::None, Value::None, Value::str(&delimiter))?;
    Ok(encode(&bela_printing::pretty::slim_pr2::function_application(f, arguments, &left, &right)))
}
pub static VSEPARATOR: Op = Op::function("slim_pr2.pretty.vseparator", "sympy_bela._runtime.slim_pr2_pretty_vseparator", &[
    pos("printer", Ty::Any), pos("p1", Ty::Any), pos("p2", Ty::Any), opt("left", Ty::Any, Lit::None), opt("right", Ty::Any, Lit::None),
    opt("delimiter", Ty::Any, Lit::Str("")), opt("ifascii_nougly", Ty::Any, Lit::Bool(false)),
], Ty::Any, vseparator).borrow_objects();
pub static HELPER_FUNCTION: Op = Op::function("slim_pr2.pretty.helper_function", "sympy_bela._runtime.slim_pr2_pretty_helper_function", &[
    pos("printer", Ty::Any), pos("func", Ty::Any), pos("args", Ty::Any), opt("sort", Ty::Any, Lit::Bool(false)), opt("func_name", Ty::Any, Lit::None),
    opt("delimiter", Ty::Any, Lit::Str(", ")), opt("elementwise", Ty::Any, Lit::Bool(false)), opt("left", Ty::Any, Lit::Str("(")), opt("right", Ty::Any, Lit::Str(")")),
], Ty::Any, helper_function).borrow_objects();

fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let first = from_value(c, &a.value(0))?;
    let rest = iter::items(c, &a.value(1))?.iter().map(|v| from_value(c, v)).collect::<Result<Vec<_>>>()?;
    Ok(encode(&first.add(&rest)))
}
fn mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let others = a.value(1);
    if slot::len(c, &others)? == 0 { return Ok(a.value(0)); }
    let first = from_value(c, &a.value(0))?;
    let rest = iter::items(c, &others)?.iter().map(|v| from_value(c, v)).collect::<Result<Vec<_>>>()?;
    Ok(encode(&first.mul(&rest)))
}
fn div(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.strict_bool(&a.value(2), "slashed")? {
        return Err(Error::NotImplemented("Can't do slashed fraction yet".into()).into());
    }
    let numerator = from_value(c, &a.value(0))?;
    let denominator = from_value(c, &a.value(1))?;
    Ok(encode(&numerator.div(&denominator)))
}
fn pow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let base = from_value(c, &a.value(0))?;
    let power = from_value(c, &a.value(1))?;
    Ok(encode(&base.pow(&power)))
}
fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = c.string(&a.value(0), "function")?;
    let mut forms = Vec::new();
    for value in &a.varargs {
        forms.push(from_value(c, &attr::call(c, value, "__pretty__", vec![])?)?);
    }
    Ok(encode(&bela_printing::pretty::slim_pr2::apply(&function, &forms)?))
}
pub static ADD: Op = Op::function("slim_pr2.pretty.add", "sympy_bela._runtime.slim_pr2_pretty_add", &[pos("slf", Ty::Any), pos("others", Ty::Any)], Ty::Any, add).borrow_objects();
pub static MUL: Op = Op::function("slim_pr2.pretty.mul", "sympy_bela._runtime.slim_pr2_pretty_mul", &[pos("slf", Ty::Any), pos("others", Ty::Any)], Ty::Any, mul).borrow_objects();
pub static DIV: Op = Op::function("slim_pr2.pretty.div", "sympy_bela._runtime.slim_pr2_pretty_div", &[pos("slf", Ty::Any), pos("den", Ty::Any), opt("slashed", Ty::Any, Lit::Bool(false))], Ty::Any, div).borrow_objects();
pub static POW: Op = Op::function("slim_pr2.pretty.pow", "sympy_bela._runtime.slim_pr2_pretty_pow", &[pos("slf", Ty::Any), pos("b", Ty::Any)], Ty::Any, pow).borrow_objects();
pub static APPLY: Op = Op::function("slim_pr2.pretty.apply", "sympy_bela._runtime.slim_pr2_pretty_apply", &[pos("function", Ty::Any), crate::op::varargs("args", Ty::Any)], Ty::Any, apply).borrow_objects();
