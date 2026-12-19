//! Str/repr container rules; every user-visible call stays a live host call.
use super::slim_pr3_support::*;
use crate::object::sort;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

fn optional(c: &Ctx<'_>, x: &Value, name: &str) -> Result<Option<Value>> {
    match get(c, x, name) {
        Ok(v) => Ok(Some(v)), Err(e) if c.host.is_attribute_error(&e) => Ok(None), Err(e) => Err(e),
    }
}
fn delegate(c: &Ctx<'_>, p: &Value, name: &str, x: &Value) -> Result<String> {
    as_string(c, &method(c, p, name, vec![x.clone()])?)
}
fn joined(c: &Ctx<'_>, p: &Value, name: &str, x: &Value) -> Result<String> {
    as_string(c, &method(c, p, name, vec![x.clone(), Value::str(", ")])?)
}
fn sorted(c: &Ctx<'_>, x: &Value) -> Result<Value> {
    let key = c.host.module_value("sympy.core.sorting", "default_sort_key", Value::Builtin("default_sort_key"))?;
    require_list(c, sort::sorted(c, x, Some(key), None)?)
}
fn str_method(c: &Ctx<'_>, name: &str, repr_strings: bool, p: &Value, e: &Value) -> Result<String> {
    Ok(match name {
        "dict" => {
            let keys = sorted(c, &method(c, e, "keys", vec![])?)?;
            let mut texts = Vec::new();
            for key in items(c, &keys)? { texts.push(format!("{}: {}", print(c, p, &key)?, print(c, p, &item(c, e, &key)?)?)); }
            format!("{{{}}}", texts.join(", "))
        }
        "Dict" => delegate(c, p, "_print_dict", e)?,
        "set" => {
            let texts = items(c, &sorted(c, e)?)?.iter().map(|v| print(c, p, v)).collect::<Result<Vec<_>>>()?;
            if texts.is_empty() { "set()".into() } else { format!("{{{}}}", texts.join(", ")) }
        }
        "frozenset" => if !c.host.truthy(e)? { "frozenset()".into() } else { format!("frozenset({})", delegate(c, p, "_print_set", e)?) },
        "list" => format!("[{}]", joined(c, p, "stringify", e)?),
        "List" => delegate(c, p, "_print_list", e)?,
        "tuple" => if c.host.len_object(e)? == 1 { format!("({},)", print(c, p, &item(c, e, &Value::int(0))?)?) } else { format!("({})", joined(c, p, "stringify", e)?) },
        "str" if repr_strings => c.host.repr(e)?,
        "str" | "int" | "Poly" | "Cycle" | "FreeGroupElement" => c.host.to_str(e)?,
        "Fraction" => {
            let n = get(c, e, "numerator")?; let d = get(c, e, "denominator")?;
            if c.host.eq(&d, &Value::int(1))? { c.host.to_str(&n)? } else { format!("{}/{}", c.host.to_str(&n)?, c.host.to_str(&d)?) }
        }
        "GaussianElement" => format!("({} + {}*I)", c.host.to_str(&get(c, e, "x")?)?, c.host.to_str(&get(c, e, "y")?)?),
        "MatrixBase" => as_string(c, &method(c, e, "_format_str", vec![p.clone()])?)?,
        _ => return Err(Error::Unsupported(format!("container method {name}")).into()),
    })
}
fn repr_matrix(c: &Ctx<'_>, p: &Value, m: &Value) -> Result<String> {
    let class = class_name(c, m)?;
    let rows = get(c, m, "rows")?; let cols = get(c, m, "cols")?;
    let r = unsigned(c, &rows, "rows")?; let cols_n = unsigned(c, &cols, "cols")?;
    if (r == 0) ^ (cols_n == 0) {
        return Ok(format!("{class}({}, {}, {})", print(c, p, &rows)?, print(c, p, &cols)?, print(c, p, &list(c, vec![])?)?));
    }
    let mut values = Vec::new();
    for i in 0..r {
        let mut row = Vec::new();
        for j in 0..cols_n { row.push(item(c, m, &Value::Tuple(vec![Value::int(i as i64), Value::int(j as i64)]))?); }
        values.push(list(c, row)?);
    }
    Ok(format!("{class}({})", print(c, p, &list(c, values)?)?))
}
fn repr_method(c: &Ctx<'_>, name: &str, p: &Value, e: &Value) -> Result<String> {
    Ok(match name {
        "list" => format!("[{}]", joined(c, p, "reprify", e)?),
        "dict" => {
            let iterator = c.host.iterator(&method(c, e, "items", vec![])?)?;
            let mut texts = Vec::new();
            while let Some(kv) = c.host.next_item(&iterator)? {
                let (k, v) = pair(c, &kv)?;
                texts.push(format!("{}: {}", delegate(c, p, "doprint", &k)?, delegate(c, p, "doprint", &v)?));
            }
            format!("{{{}}}", texts.join(", "))
        }
        "set" => if !c.host.truthy(e)? { "set()".into() } else { format!("{{{}}}", joined(c, p, "reprify", e)?) },
        "tuple" => if c.host.len_object(e)? == 1 { format!("({},)", print(c, p, &item(c, e, &Value::int(0))?)?) } else { format!("({})", joined(c, p, "reprify", e)?) },
        "str" | "Cycle" => c.host.repr(e)?,
        "FunctionClass" => {
            let n = get(c, e, "__name__")?;
            let undefined = if c.host.is_type(e) {
                let base = c.host.module_value("sympy.core.function", "AppliedUndef", Value::Class("AppliedUndef".into()))?;
                c.host.subclass_of(e, &base)?
            } else { false };
            if undefined { format!("Function({})", c.host.repr(&n)?) } else { c.host.to_str(&n)? }
        }
        "MatrixBase" => repr_matrix(c, p, e)?,
        _ => return Err(Error::Unsupported(format!("repr container method {name}")).into()),
    })
}
fn method_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mode = c.string(&a.value(0), "mode")?;
    let name = c.string(&a.value(1), "name")?;
    let (p, e) = (a.value(2), a.value(3));
    Ok(Value::str(&if mode == "repr" { repr_method(c, &name, &p, &e)? } else { str_method(c, &name, mode == "strrepr", &p, &e)? }))
}
fn str_empty(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    let text = if instance(c, &e, "builtins", "str")? { as_string(c, &e)? }
        else if instance(c, &e, "sympy.core.basic", "Basic")? { c.host.repr(&e)? } else { c.host.to_str(&e)? };
    Ok(Value::str(&text))
}
fn repr_empty(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, e) = (a.value(0), a.value(1));
    if instance(c, &e, "builtins", "str")? { return Ok(Value::str(&as_string(c, &e)?)); }
    if let Some(m) = optional(c, &e, "__srepr__")? { return Ok(Value::str(&as_string(c, &c.host.call_object(&m, vec![])?)?)); }
    if let Some(args) = optional(c, &e, "args")? {
        if optional(c, &args, "__iter__")?.is_some() {
            let iterator = c.host.iterator(&args)?;
            let mut parts = Vec::new();
            while let Some(x) = c.host.next_item(&iterator)? { parts.push(print(c, &p, &x)?); }
            let name = get(c, &get(c, &e, "__class__")?, "__name__")?;
            return Ok(Value::str(&format!("{}({})", c.host.to_str(&name)?, parts.join(", "))));
        }
    }
    if let Some(module) = optional(c, &e, "__module__")? {
        if let Some(name) = optional(c, &e, "__name__")? { return Ok(Value::str(&format!("<'{}.{}'>", c.host.to_str(&module)?, c.host.to_str(&name)?))); }
    }
    str_value(c, &e)
}
fn parenthesize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let strict = boolean(c, &a.value(3), "strict")?;
    let (p, e, level) = (a.value(0), a.value(1), a.value(2));
    let prec = super::printing_metadata_tier3::precedence_value(c, &e)?;
    let s = print(c, &p, &e)?;
    let lower = c.host.rich_compare("<", &prec, &level)?;
    let parens = c.host.truthy(&lower)? || (!strict && c.host.truthy(&c.host.rich_compare("<=", &prec, &level)?)?);
    Ok(Value::str(&if parens { format!("({s})") } else { s }))
}
fn stringify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sep = text_arg(c, &a.value(2), "sep")?;
    let (p, args, level) = (a.value(0), a.value(1), a.value(3));
    let level = if c.host.same_object(&level, &Value::None) { Value::int(0) } else { level };
    let iterator = c.host.iterator(&args)?;
    let mut parts = Vec::new();
    while let Some(x) = c.host.next_item(&iterator)? { parts.push(as_string(c, &method(c, &p, "parenthesize", vec![x, level.clone()])?)?); }
    Ok(Value::str(&parts.join(&sep)))
}
fn reprify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sep = text_arg(c, &a.value(2), "sep")?;
    let iterator = c.host.iterator(&a.value(1))?;
    let mut parts = Vec::new();
    while let Some(x) = c.host.next_item(&iterator)? { parts.push(delegate(c, &a.value(0), "doprint", &x)?); }
    Ok(Value::str(&parts.join(&sep)))
}
pub static METHOD: Op = Op::function("slim_pr3_containers_method", "sympy_bela._runtime.slim_pr3_containers_method", &[pos("mode", Ty::Str), pos("name", Ty::Str), pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Str, method_op).borrow_objects();
pub static STR_EMPTY: Op = Op::function("slim_pr3_str_empty", "sympy_bela._runtime.slim_pr3_str_empty", &[pos("expr", Ty::Any)], Ty::Str, str_empty).borrow_objects();
pub static REPR_EMPTY: Op = Op::function("slim_pr3_repr_empty", "sympy_bela._runtime.slim_pr3_repr_empty", &[pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Str, repr_empty).borrow_objects();
pub static PAREN: Op = Op::function("slim_pr3_parenthesize", "sympy_bela._runtime.slim_pr3_parenthesize", &[pos("printer", Ty::Any), pos("item", Ty::Any), pos("level", Ty::Any), pos("strict", Ty::Any)], Ty::Str, parenthesize).borrow_objects();
pub static STRINGIFY: Op = Op::function("slim_pr3_stringify", "sympy_bela._runtime.slim_pr3_stringify", &[pos("printer", Ty::Any), pos("args", Ty::Any), pos("sep", Ty::Str), pos("level", Ty::Any)], Ty::Str, stringify).borrow_objects();
pub static REPRIFY: Op = Op::function("slim_pr3_reprify", "sympy_bela._runtime.slim_pr3_reprify", &[pos("printer", Ty::Any), pos("args", Ty::Any), pos("sep", Ty::Str)], Ty::Str, reprify).borrow_objects();
crate::register_ops! { METHOD, STR_EMPTY, REPR_EMPTY, PAREN, STRINGIFY, REPRIFY, }
