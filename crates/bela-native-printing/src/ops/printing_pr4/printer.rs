//! Printer selection and ordered namespace-key merge. Selection is a source
//! plan, not a replacement class: the adapter captures the actual class before
//! requesting settings, preserving namespace mutations and callback ordering.
use super::protocol::*;
use crate::{Ctx, Result, Value};
fn present(c: &Ctx<'_>, name: &str, namespaces: &[Value]) -> Result<bool> {
    for namespace in namespaces {
        if c.string_value(namespace).is_some_and(|s| s == name) {
            return Ok(true);
        }
        if let Some(value) = c.host.optional_attribute(namespace, "__name__")?
            && c.string_value(&value).is_some_and(|s| s == name)
        {
            return Ok(true);
        }
    }
    Ok(false)
}
pub fn select(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let namespaces = c.host.tuple_items(&a.value(0))?;
    for (module, path, class) in bela_printing::lambdify::modules::PRINTER_PRIORITY {
        if present(c, module, &namespaces)? {
            return Ok(Value::Tuple(vec![Value::str(path), Value::str(class)]));
        }
    }
    Ok(Value::Tuple(vec![
        Value::str("sympy.printing.pycode"),
        Value::str("PythonCodePrinter"),
    ]))
}
pub fn settings(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let namespaces = c.host.tuple_items(&a.value(0))?;
    let functions = dictionary(c)?;
    for namespace in namespaces.iter().rev() {
        if kind(c, namespace, "dict")? {
            // d.keys() snapshots builtin keys before any set_item hash callback.
            let keys = {
                let view = builtin_call(c, "dict", "keys", vec![namespace.clone()])?;
                values(c, &view)?
            };
            for key in keys {
                put(c, &functions, key.clone(), key)?;
            }
        }
    }
    let settings = dictionary(c)?;
    for (name, value) in [
        ("fully_qualified_modules", Value::Bool(false)),
        ("inline", Value::Bool(true)),
        ("allow_unknown_functions", Value::Bool(true)),
        ("user_functions", functions),
    ] {
        put(c, &settings, Value::str(name), value)?;
    }
    Ok(settings)
}
