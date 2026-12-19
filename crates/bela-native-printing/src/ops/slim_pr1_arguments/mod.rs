//! CodePrinter argument policy. These kernels inspect runtime builtin types;
//! neither adapter decides how lists, tuples, mappings or assign_to behave.
use crate::object::attr;
use crate::{Ctx, Result, Value};
use bela_core::Expr;
use bela_code_printing::code::Item;

pub fn sympified(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Some(expression) = c.host.native_expression(value)? { return Ok(expression); }
    if let Ok(expression) = c.host.convert(c.core, value) { return Ok(expression); }
    let function = c.host.module_value("sympy.core", "sympify", Value::None)?;
    let result = if function.is_none() {
        c.host.sympify_with(c.core, value, &crate::SympifyOptions::default())?
    } else { c.host.call_kw_preserving(&function, vec![value.clone()], vec![])? };
    c.host.convert(c.core, &result)
}
fn list_iterator(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        super::slim_pr1_values::list_call(c, "__iter__", vec![value.clone()])
    } else { c.host.iterator(value) }
}
fn list_items(c: &Ctx<'_>, value: &Value, mut convert: impl FnMut(Value) -> Result<Item>) -> Result<Vec<Item>> {
    let iterator = list_iterator(c, value)?;
    let mut items = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? { items.push(convert(value)?); }
    Ok(items)
}

pub fn element(c: &Ctx<'_>, value: &Value) -> Result<Item> {
    if c.host.builtin_type_is(value, "list", false)? {
        return Ok(Item::List(list_items(c, value, |value| element(c, &value))?));
    }
    if c.host.builtin_type_is(value, "tuple", false)? {
        let items = c.host.tuple_items(value)?.iter().map(|value| element(c, value)).collect::<Result<_>>()?;
        return Ok(bela_code_printing::code::slim_pr1::tuple(items));
    }
    Ok(Item::Expr(sympified(c, value)?))
}

/// A builtin dict is retained, not copied. A symbolic Dict is accumulated
/// into a fresh builtin dictionary, preserving hashing/callback order.
pub fn as_dict(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    if c.host.builtin_type_is(value, "dict", false)? { return Ok(Some(value.clone())); }
    let class = c.host.module_value("sympy.containers", "Dict", Value::Class("Dict".into()))?;
    if !c.host.instance_of(value, &class)? { return Ok(None); }
    let result = super::slim_pr1_values::dictionary(c, vec![])?;
    let pairs = attr::call(c, value, "items", vec![])?;
    let iterator = c.host.iterator(&pairs)?;
    while let Some(pair) = c.host.next_object(&iterator)? {
        let pair = super::slim_pr1_callbacks::fixed_tuple(c, &pair, 2)?;
        super::slim_pr1_values::dict_call(c, "__setitem__", vec![result.clone(), pair[0].clone(), pair[1].clone()])?;
    }
    Ok(Some(result))
}

pub fn top_item(c: &Ctx<'_>, value: &Value, assigned: bool) -> Result<Item> {
    if c.host.builtin_type_is(value, "list", false)? {
        return Ok(Item::List(list_items(c, value, |value| element(c, &value))?));
    }
    if c.host.builtin_type_is(value, "tuple", false)? {
        let items = c.host.tuple_items(value)?.iter().map(|value| element(c, value)).collect::<Result<_>>()?;
        return Ok(if assigned { Item::PyTuple(items) } else { bela_code_printing::code::slim_pr1::tuple(items) });
    }
    if let Some(mapping) = as_dict(c, value)? {
        let iterator = c.host.builtin_dict_iterator(&mapping)?.expect("dictionary");
        let mut items = Vec::new();
        while let Some(pair) = c.host.next_object(&iterator)? {
            let pair = c.host.tuple_items(&pair)?;
            items.push((c.host.convert(c.core, &pair[0])?, element(c, &pair[1])?));
        }
        return Ok(Item::Dict(items));
    }
    if assigned && c.host.builtin_type_is(value, "str", false)? { return Ok(Item::Str(c.string(value, "expr")?)); }
    Ok(Item::Expr(sympified(c, value)?))
}

/// The `_print` dispatch path only accepts containers whose descendants are
/// already native (unlike doprint, it must not sympify arbitrary strings).
pub fn py_item(c: &Ctx<'_>, value: &Value) -> Option<Item> {
    if let Ok(Some(mapping)) = as_dict(c, value) {
        let iterator = c.host.builtin_dict_iterator(&mapping).ok()??;
        let mut items = vec![];
        while let Some(pair) = c.host.next_object(&iterator).ok()? {
            let pair = c.host.tuple_items(&pair).ok()?;
            items.push((c.host.convert(c.core, &pair[0]).ok()?, py_item(c, &pair[1])?));
        }
        return Some(Item::Dict(items));
    }
    if let Some(expression) = c.host.native_expression(value).ok()? { return Some(Item::Expr(expression)); }
    if c.host.builtin_type_is(value, "str", false).ok()? {
        return c.string(value, "item").ok().map(Item::Str);
    }
    if c.host.builtin_type_is(value, "list", false).ok()? {
        let iterator = list_iterator(c, value).ok()?;
        let mut items = vec![];
        while let Some(value) = c.host.next_object(&iterator).ok()? { items.push(py_item(c, &value)?); }
        return Some(Item::PyList(items));
    }
    if c.host.builtin_type_is(value, "tuple", false).ok()? {
        return c.host.tuple_items(value).ok()?.iter().map(|value| py_item(c, value))
            .collect::<Option<Vec<_>>>().map(Item::PyTuple);
    }
    None
}

pub fn sparse_guard(c: &Ctx<'_>, printer: &Value, expression: &Value) -> Result<Option<String>> {
    // Portable mathematical matrices have no mutable runtime representation.
    if !c.host.exports_containers() && matches!(expression, Value::Expr(_)) { return Ok(None); }
    let class = c.host.class_of(expression)?;
    let mro = attr::get(c, &class, "__mro__")?;
    let iterator = c.host.iterator(&mro)?;
    let mut sparse = false;
    while let Some(class) = c.host.next_object(&iterator)? {
        let name = attr::get(c, &class, "__name__")?;
        if c.host.eq(&name, &Value::str("SparseRepMatrix"))? { sparse = true; }
    }
    let settings = attr::get(c, printer, "_settings")?;
    let strict = match crate::object::slot::get_item(c, &settings, &Value::str("strict")) {
        Ok(value) => c.host.truthy(&value)?, Err(_) => false,
    };
    if !sparse || !strict { return Ok(None); }
    let printer_class = c.host.class_of(printer)?;
    let printer_type = c.host.repr(&printer_class)?;
    let expression_type = c.host.repr(&class)?;
    Ok(Some(format!("Unsupported by {printer_type}: {expression_type}\nSet the printer option 'strict' to False in order to generate partially printed code.")))
}

pub fn assign_item(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<Item> {
    if c.host.builtin_type_is(value, "list", false)? {
        return Ok(Item::PyList(list_items(c, value, |value| assign_item(c, printer, &value))?));
    }
    if c.host.builtin_type_is(value, "tuple", false)? {
        return Ok(Item::PyTuple(c.host.tuple_items(value)?.iter()
            .map(|value| assign_item(c, printer, value)).collect::<Result<_>>()?));
    }
    if c.host.builtin_type_is(value, "str", false)? { return Ok(Item::Str(c.string(value, "assign_to")?)); }
    if let Some(expression) = c.host.native_expression(value)? { return Ok(Item::Expr(expression)); }
    Err(bela_core::Error::Type(format!("{} cannot assign to object of type {}",
        c.host.type_name(printer), c.host.type_repr(value))).into())
}
