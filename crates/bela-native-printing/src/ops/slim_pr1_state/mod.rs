//! Writeback policy for code-printer records, shared by both adapters.
use crate::object::{attr, slot};
use crate::{Ctx, Result, Value};
use bela_code_printing::code::State;
use super::slim_pr1_objects::optional_attr;

fn list_call(c: &Ctx<'_>, list: &Value, method: &str, items: Vec<Value>) -> Result<Value> {
    let mut args = vec![list.clone()];
    args.extend(items);
    super::slim_pr1_values::list_call(c, method, args)
}
fn mutable_list(c: &Ctx<'_>, printer: &Value, name: &str, value: Value) -> Result<Value> {
    if !c.host.exports_containers() && let Value::List(items) = value {
        let value = Value::Shared(crate::object::list::new(items).object());
        attr::set(c, printer, name, value.clone())?;
        return Ok(value);
    }
    Ok(value)
}
fn append_names(c: &Ctx<'_>, printer: &Value, name: &str, items: &[String], skip_module_names: bool) -> Result<()> {
    let Some(list) = optional_attr(c, printer, name)? else { return Ok(()); };
    if !c.host.builtin_type_is(&list, "list", false)? { return Ok(()); }
    let list = mutable_list(c, printer, name, list)?;
    // The original imports the root module even for an empty list; keep the
    // lookup inside this operation rather than caching class/module facts.
    let marker = if c.host.exports_containers() { c.host.list_value(&Value::List(vec![]))? }
        else { Value::Shared(crate::object::list::new(vec![]).object()) };
    let _module = c.host.module_value("sympy", "__name__", Value::None)?;
    for item in items {
        if skip_module_names {
            let found = match c.host.module_value("sympy", item, marker.clone()) {
                Ok(value) => value,
                Err(error) if c.host.is_attribute_error(&error) => marker.clone(),
                Err(error) => return Err(error),
            };
            if !c.host.same_object(&found, &marker) { continue; }
        }
        let value = Value::str(item);
        if !slot::contains(c, &list, &value)? { list_call(c, &list, "append", vec![value])?; }
    }
    Ok(())
}

pub fn load_fortran(c: &Ctx<'_>, printer: &Value, state: &mut State) -> Result<()> {
    if let Some(mapping) = optional_attr(c, printer, "mangled_symbols")?
        && let Some(iterator) = c.host.builtin_dict_iterator(&mapping)? {
        while let Some(pair) = c.host.next_object(&iterator)? {
            let pair = c.host.tuple_items(&pair)?;
            if let (Ok(key), Ok(value)) = (c.host.convert(c.core, &pair[0]), c.host.convert(c.core, &pair[1])) { state.mangled.push((key, value)); }
        }
    }
    if let Some(names) = optional_attr(c, printer, "used_name")? {
        state.used_names = super::slim_pr1_text::lines(c, &names).unwrap_or_default();
    }
    Ok(())
}
fn fortran(c: &Ctx<'_>, printer: &Value, state: &State) -> Result<()> {
    if let Some(uses) = optional_attr(c, printer, "module_uses")? {
        for (module, name) in &state.module_uses {
            let target = slot::get_item(c, &uses, &Value::str(module))?;
            attr::call(c, &target, "add", vec![Value::str(name)])?;
        }
    }
    if let Some(mapping) = optional_attr(c, printer, "mangled_symbols")?
        && c.host.builtin_type_is(&mapping, "dict", false)? {
        let promote = !c.host.exports_containers() && matches!(&mapping, Value::Dict(_));
        let mapping = super::slim_pr1_values::mutable_dict(c, mapping)?;
        if promote { attr::set(c, printer, "mangled_symbols", mapping.clone())?; }
        for (key, value) in &state.mangled {
            super::slim_pr1_values::dict_call(c, "__setitem__", vec![mapping.clone(), Value::Expr(key.clone()), Value::Expr(value.clone())])?;
        }
    }
    if let Some(list) = optional_attr(c, printer, "used_name")?
        && c.host.builtin_type_is(&list, "list", false)? {
        let list = mutable_list(c, printer, "used_name", list)?;
        let length = list_call(c, &list, "__len__", vec![])?;
        let length = c.host.index_integer(&length)?.to_i64().and_then(|length| usize::try_from(length).ok()).expect("list length");
        for name in state.used_names.iter().skip(length) { list_call(c, &list, "append", vec![Value::str(name)])?; }
    }
    Ok(())
}

pub fn sync(c: &Ctx<'_>, printer: &Value, state: State) -> Result<()> {
    if !state.symbols.is_empty() || !state.functions.is_empty() {
        append_names(c, printer, "symbols", &state.symbols, false)?;
        append_names(c, printer, "functions", &state.functions, true)?;
    }
    if !state.mangled.is_empty() || !state.used_names.is_empty() || !state.module_uses.is_empty() { fortran(c, printer, &state)?; }
    if !state.imports.is_empty() && let Some(imports) = optional_attr(c, printer, "module_imports")? {
        for (module, name) in state.imports {
            let target = slot::get_item(c, &imports, &Value::str(&module))?;
            attr::call(c, &target, "add", vec![Value::str(&name)])?;
        }
    }
    if !state.not_supported.is_empty() && let Some(unsupported) = optional_attr(c, printer, "_not_supported")? {
        for expression in state.not_supported { let _ = attr::call(c, &unsupported, "add", vec![Value::Expr(expression)]); }
    }
    for (name, items) in [("headers", &state.headers), ("libraries", &state.libraries), ("macros", &state.macros)] {
        if !items.is_empty() && let Some(target) = optional_attr(c, printer, name)? {
            for item in items { attr::call(c, &target, "add", vec![Value::str(item)])?; }
        }
    }
    if !state.number_symbols.is_empty() && let Some(numbers) = optional_attr(c, printer, "_number_symbols")? {
        for (key, value) in state.number_symbols {
            attr::call(c, &numbers, "add", vec![Value::Tuple(vec![Value::Expr(key), Value::Expr(value)])])?;
        }
    }
    Ok(())
}
