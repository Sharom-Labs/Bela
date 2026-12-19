//! Eligibility of the default shared printer path, independent of PyO3.
use super::slim_pr3_support::*;
use crate::{Ctx, Result, Value};
use bela_core::{Expr, Node};

pub fn fraction_kind(printer: &str) -> bool {
    matches!(printer, "sympy.printing.str.StrPrinter" | "sympy.printing.str.StrReprPrinter")
}
pub struct FractionView { pub object: Value, pub rational: Value, pub domain: Value, pub domain_owner: Value }
/// Runtime type codecs only; all eligibility decisions stay in this module.
pub type DictionaryMetadata = std::sync::Arc<[(String, bool)]>;
pub struct TypeCodec {
    pub dictionary: fn(&Ctx<'_>, &Value) -> Result<DictionaryMetadata>,
}
fn has(c: &Ctx<'_>, o: &Value, name: &str) -> Result<bool> {
    // A runtime's own optional lookup: no AttributeError is built per probe.
    if c.host.exports_containers() {
        return Ok(c.host.optional_attribute(o, name)?.is_some());
    }
    match get(c, o, name) {
        Ok(_) => Ok(true), Err(e) if c.host.is_attribute_error(&e) => Ok(false), Err(e) => Err(e),
    }
}
pub fn fraction_object(c: &Ctx<'_>, object: &Value) -> Result<bool> { Ok(!has(c, object, "_sympystr")?) }
pub fn fraction_class(c: &Ctx<'_>, printer: &str, view: FractionView, codec: &TypeCodec) -> Result<bool> {
    if !fraction_kind(printer) { return Ok(false); }
    let domain_class = c.host.class_of(&view.domain)?;
    if has(c, &view.rational, "_sympystr")? || has(c, &domain_class, "_sympystr")? { return Ok(false); }
    for (class, owner) in [(&view.rational, &view.rational), (&domain_class, &view.domain_owner)] {
        let method = get(c, class, "__str__")?;
        let owner_ok = get(c, &method, "__objclass__").is_ok_and(|o| c.host.same_object(&o, owner));
        if !owner_ok { return Ok(false); }
    }
    let (module, class) = printer.rsplit_once('.').expect("a printer path");
    let cls = c.host.module_value(module, class, Value::Class(class.into()))?;
    if c.string(&get(c, &cls, "__module__")?, "__module__")?.replacen("sympy", "sympy_bela", 1) != module.replacen("sympy", "sympy_bela", 1)
        || c.string(&get(c, &cls, "__qualname__")?, "__qualname__")? != class { return Ok(false); }
    let pm = get(c, &cls, "printmethod")?;
    if c.host.str_arg(&pm).as_deref() != Some("_sympystr") { return Ok(false); }
    for (name, qualname) in [("_print", "Printer._print"), ("doprint", "Printer.doprint")] {
        let method = get(c, &cls, name)?;
        if c.string(&get(c, &method, "__module__")?, "__module__")? != "sympy_bela.printing.printer"
            || c.string(&get(c, &method, "__qualname__")?, "__qualname__")? != qualname { return Ok(false); }
    }
    for (name, builtin) in (codec.dictionary)(c, &cls)?.iter() {
        if name.starts_with("_print_") && !builtin { return Ok(false); }
        if matches!(name.as_str(), "_print" | "doprint") { return Ok(false); }
    }
    let empty = get(c, &cls, "emptyPrinter")?;
    Ok(c.string(&get(c, &empty, "__module__")?, "__module__")? == "sympy_bela.printing.str"
        && c.string(&get(c, &empty, "__qualname__")?, "__qualname__")? == "StrPrinter.emptyPrinter")
}
pub fn fraction_instance(c: &Ctx<'_>, printer: &Value) -> Result<bool> {
    let cls = c.host.module_value("sympy.printing.str", "StrPrinter", Value::Class("StrPrinter".into()))?;
    if !c.host.same_object(&c.host.class_of(printer)?, &cls) { return Ok(false); }
    let dictionary = get(c, printer, "__dict__")?;
    let keys = method(c, &dictionary, "keys", vec![])?;
    for key in items(c, &keys)? {
        let name = c.string(&key, "name")?;
        if (name.starts_with("_print") && name != "_print_level") || matches!(name.as_str(), "doprint" | "emptyPrinter") { return Ok(false); }
    }
    let string_class = c.host.module_value("builtins", "str", Value::Class("str".into()))?;
    let str_ok = item(c, &dictionary, &Value::str("_str")).is_ok_and(|v| c.host.same_object(&v, &string_class));
    if !str_ok { return Ok(false); }
    let level = match item(c, &dictionary, &Value::str("_print_level")) {
        Ok(v) => v, Err(e) if c.host.is_key_error(&e) => return Ok(false), Err(e) => return Err(e),
    };
    let int_class = c.host.module_value("builtins", "int", Value::Class("int".into()))?;
    Ok(c.host.same_object(&c.host.class_of(&level)?, &int_class) && c.index(&level, "level").ok() == Some(0))
}
fn native_value(v: &Value, exprs: &mut Vec<Expr>) -> bool {
    match v {
        Value::Foreign(_) | Value::Iter(_) | Value::Builtin(_) => false,
        Value::Expr(e) => { exprs.push(e.clone()); true },
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) | Value::FrozenSet(xs) => xs.iter().all(|v| native_value(v, exprs)),
        Value::Dict(kv) => kv.iter().all(|(k, v)| native_value(k, exprs) && native_value(v, exprs)),
        _ => true,
    }
}
pub fn candidates(expr: &Value, settings: &[(String, Value)], assign: Option<&Value>, fraction: bool) -> Option<Vec<Expr>> {
    let mut exprs = Vec::new();
    if (!fraction && !native_value(expr, &mut exprs)) || !settings.iter().all(|(_, v)| native_value(v, &mut exprs))
        || !assign.is_none_or(|v| native_value(v, &mut exprs)) { return None; }
    Some(exprs)
}
pub fn printmethod(c: &Ctx<'_>, printer: &str) -> Result<Option<String>> {
    let (module, class) = printer.rsplit_once('.').unwrap_or(("", printer));
    let cls = c.host.module_value(module, class, Value::Class(class.into()))?;
    let pm = get(c, &cls, "printmethod")?;
    if c.host.same_object(&pm, &Value::None) { return Ok(None); }
    Ok(Some(c.string(&pm, "printmethod")?))
}
pub fn host_prints(c: &Ctx<'_>, exprs: &[Expr], printmethod: Option<&str>) -> Result<bool> {
    let mut seen = Vec::new();
    host_prints_with(exprs, printmethod, |node, pm| {
        let cls = c.host.class_of(&Value::Expr(node.clone()))?;
        if seen.iter().any(|v| c.host.same_object(v, &cls)) { return Ok(false); }
        seen.push(cls.clone());
        has(c, &cls, pm)
    })
}
/// Runtime class/attribute projection is a codec; traversal and eligibility
/// stay shared. Adapters can probe a type without allocating a hosted value
/// for each node, while keeping live class mutation and rebinding visible.
pub fn host_prints_with(
    exprs: &[Expr],
    printmethod: Option<&str>,
    mut class_has_method: impl FnMut(&Expr, &str) -> Result<bool>,
) -> Result<bool> {
    let mut needs_host = |node: &Expr| -> Result<bool> {
        if let Node::Apply(h, _) = node.node() {
            if !h.is_undefined() || h.def().is_some() { return Ok(true); }
        }
        match printmethod {
            Some(pm) => class_has_method(node, pm),
            None => Ok(false),
        }
    };
    for e in exprs {
        if e.has_opaque() { return Ok(true); }
        // Large Python containers commonly contain only atomic expressions.
        // Still check each live class, but avoid a DAG traversal per leaf.
        if e.args().is_empty() {
            if needs_host(e)? { return Ok(true); }
            continue;
        }
        for node in bela_core::traverse::post_order(std::slice::from_ref(e)) {
            if needs_host(&node)? { return Ok(true); }
        }
    }
    Ok(false)
}
