//! Conditional printer tables and implementation callbacks. Values stay
//! retained across host calls, including callbacks that mutate a table.
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use super::slim_pr1_objects::optional_attr;

fn tuple(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    if !c.host.is_tuple(value)? {
        return Err(bela_core::Error::Type(format!(
            "'{}' object is not an instance of 'tuple'", c.host.type_name(value)
        )).into());
    }
    c.host.tuple_items(value)
}
pub(super) fn fixed_tuple(c: &Ctx<'_>, value: &Value, length: usize) -> Result<Vec<Value>> {
    let items = tuple(c, value)?;
    if items.len() != length {
        return Err(bela_core::Error::InvalidArgument(format!(
            "expected tuple of length {}, but got tuple of length {}", length, items.len()
        )).into());
    }
    Ok(items)
}
fn string(c: &Ctx<'_>, value: &Value) -> Result<String> {
    match c.string_value(value) {
        Some(text) => Ok(text),
        None => c.host.to_str(value),
    }
}
fn args(c: &Ctx<'_>, object: &Value) -> Result<(Value, Vec<Value>)> {
    let args = attr::get(c, object, "args")?;
    let values = tuple(c, &args)?;
    Ok((args, values))
}
fn entries(c: &Ctx<'_>, printer: &Value, name: &str) -> Result<Value> {
    let functions = attr::get(c, printer, "known_functions")?;
    slot::get_item(c, &functions, &Value::str(name))
}

pub fn conditional(c: &Ctx<'_>, printer: &Value, object: &Value, name: &str) -> Result<Option<String>> {
    let (args, values) = args(c, object)?;
    let entries = entries(c, printer, name)?;
    let iterator = c.host.iterator(&entries)?;
    let mut function = None;
    while let Some(entry) = c.host.next_object(&iterator)? {
        // The old tuple cast precedes both subscriptions. Do not unpack the
        // whole entry (extra entries are allowed and must not be touched).
        tuple(c, &entry)?;
        let condition = slot::get_item(c, &entry, &Value::int(0))?;
        function = Some(slot::get_item(c, &entry, &Value::int(1))?);
        let result = c.host.call_kw_preserving(&condition, values.clone(), vec![])?;
        if c.host.truthy(&result)? { break; }
    }
    let Some(function) = function.filter(|value| !super::slim_pr2_settings::nil(c, &value)) else { return Ok(None); };
    let mut parens = Vec::with_capacity(values.len());
    for value in &values {
        parens.push(attr::call(c, printer, "parenthesize", vec![value.clone(), Value::int(0)])?);
    }
    match c.host.call_kw_preserving(&function, parens, vec![]) {
        Ok(printed) => string(c, &printed).map(Some),
        Err(error) if crate::exception_class(&error) == Some("TypeError") => {
            let printed = attr::call(c, printer, "stringify", vec![args, Value::str(", ")])?;
            Ok(Some(format!("{}({})", c.host.to_str(&function)?, string(c, &printed)?)))
        }
        Err(error) => Err(error),
    }
}

pub fn choose(c: &Ctx<'_>, printer: &Value, object: &Value, name: &str) -> Result<Option<String>> {
    let (_, values) = args(c, object)?;
    let entries = entries(c, printer, name)?;
    let iterator = c.host.iterator(&entries)?;
    while let Some(entry) = c.host.next_object(&iterator)? {
        tuple(c, &entry)?;
        let condition = slot::get_item(c, &entry, &Value::int(0))?;
        let result = c.host.call_kw_preserving(&condition, values.clone(), vec![])?;
        if c.host.truthy(&result)? {
            // Lookup after the callback: it may have changed the entry.
            let function = slot::get_item(c, &entry, &Value::int(1))?;
            return c.host.to_str(&function).map(Some);
        }
    }
    Ok(None)
}

pub fn styled(c: &Ctx<'_>, printer: &Value, object: &Value, name: &str) -> Result<Option<String>> {
    let entries = entries(c, printer, name)?;
    let class = c.host.class_of(printer)?;
    let own = attr::get(c, &class, "_rust_conditional")?;
    // This was PyDict::get_item: a missing key is not an error.
    let own = super::slim_pr1_values::dict_call(c, "get", vec![own, Value::str(name)])?;
    if !own.is_none() && c.host.same_object(&own, &entries) { return Ok(None); }
    let (_, values) = args(c, object)?;
    let iterator = c.host.iterator(&entries)?;
    let mut function = None;
    let mut style = 1;
    while let Some(entry) = c.host.next_object(&iterator)? {
        let triple = fixed_tuple(c, &entry, 3)?;
        function = Some(triple[1].clone());
        style = c.host.index_integer(&triple[2])?.to_i64().ok_or_else(||
            bela_core::Error::Overflow("Python int too large to convert to C long".into()))?;
        let result = c.host.call_kw_preserving(&triple[0], values.clone(), vec![])?;
        if c.host.truthy(&result)? { break; }
    }
    Ok(Some(match function.filter(|value| !super::slim_pr2_settings::nil(c, &value)) {
        Some(function) => format!("{style}\t{}", c.host.to_str(&function)?),
        None => String::new(),
    }))
}

pub fn implemented(c: &Ctx<'_>, printer: &Value, object: &Value, any: bool) -> Result<Option<String>> {
    let source = if any { object.clone() } else { c.host.class_of(object)? };
    let Some(implementation) = optional_attr(c, &source, "_imp_")? else { return Ok(None); };
    if !any {
        let lambda = c.host.module_value("sympy", "Lambda", Value::Class("Lambda".into()))?;
        if !c.host.instance_of(&implementation, &lambda)? { return Ok(None); }
    }
    let (_, values) = args(c, object)?;
    let body = c.host.call_kw_preserving(&implementation, values, vec![])?;
    let printed = attr::call(c, printer, "_print", vec![body])?;
    let printed = string(c, &printed)?;
    Ok(Some(if any { format!("({printed})") } else { printed }))
}

pub fn function_hook(c: &Ctx<'_>, printer: &Value, object: &Value, method: &str, name: &str) -> Result<Option<String>> {
    match method {
        "conditional" => conditional(c, printer, object, name),
        "choose" => choose(c, printer, object, name),
        "styled" => styled(c, printer, object, name),
        "implemented" => implemented(c, printer, object, false),
        "implemented_any" => implemented(c, printer, object, true),
        _ => Err(bela_core::Error::InvalidArgument(format!("unknown printer hook {method:?}")).into()),
    }
}

pub static FUNCTION_HOOK: Op = Op::function(
    "_slim_pr1_function_hook", "sympy_bela._runtime._slim_pr1_function_hook",
    &[pos("printer", Ty::Any), pos("expr", Ty::Any), pos("method", Ty::Str), pos("name", Ty::Str)], Ty::Any,
    |c, a| {
        let printer = a.value(0);
        let object = a.value(1);
        let method = c.string(&a.value(2), "method")?;
        let name = c.string(&a.value(3), "name")?;
        let result = function_hook(c, &printer, &object, &method, &name)?;
        Ok(result.map_or(Value::None, |text| Value::str(&text)))
    },
).borrow_objects();

crate::register_ops! { FUNCTION_HOOK }
