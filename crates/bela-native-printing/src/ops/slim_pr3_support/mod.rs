//! Miscellaneous printer runtime primitives, using the existing A6 protocols.
use crate::object::{attr, iter, slot};
use crate::{Ctx, Result, Value};
use num_traits::ToPrimitive;

pub(crate) fn get(c: &Ctx<'_>, o: &Value, name: &str) -> Result<Value> {
    attr::get(c, o, name)
}
pub(crate) fn items(c: &Ctx<'_>, o: &Value) -> Result<Vec<Value>> {
    iter::items(c, o)
}
pub(crate) fn item(c: &Ctx<'_>, o: &Value, key: &Value) -> Result<Value> {
    slot::get_item(c, o, key)
}
pub(crate) fn method(c: &Ctx<'_>, o: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    c.host.call_method(o, name, args, vec![])
}
pub(crate) fn print(c: &Ctx<'_>, p: &Value, x: &Value) -> Result<String> {
    let out = method(c, p, "_print", vec![x.clone()])?;
    // PyO3's original as_string takes a string verbatim, otherwise str().
    as_string(c, &out)
}
pub(crate) fn as_string(c: &Ctx<'_>, x: &Value) -> Result<String> {
    if let Value::Str(s) = x { return Ok(s.to_string()); }
    if let Some(s) = c.host.str_arg(x) { return Ok(s); }
    c.host.to_str(x)
}
pub(crate) fn class_name(c: &Ctx<'_>, x: &Value) -> Result<String> {
    Ok(c.host.type_name(x))
}
pub(crate) fn instance(c: &Ctx<'_>, x: &Value, module: &str, name: &str) -> Result<bool> {
    let cls = c.host.module_value(module, name, Value::Class(name.into()))?;
    c.host.instance_of(x, &cls)
}
pub(crate) fn list(c: &Ctx<'_>, xs: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.list_value(&Value::List(xs))
    } else {
        Ok(Value::Shared(crate::object::list::new(xs).object()))
    }
}
pub(crate) fn dict(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.dictionary(vec![])
    } else {
        Ok(Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object()))
    }
}
/// PyO3's bool extraction (not Python's general truth conversion).
pub(crate) fn boolean(c: &Ctx<'_>, x: &Value, argument: &str) -> Result<bool> {
    match c.host.strict_bool(x, argument) {
        Ok(value) => Ok(value),
        Err(e) => {
            let class = c.host.module_value("builtins", "TypeError", Value::Class("TypeError".into()))?;
            if c.host.exception_matches(&e, &class)? {
                Err(bela_core::Error::Type(format!("argument '{argument}': {}", crate::error::error_message(&e))).into())
            } else { Err(e) }
        }
    }
}

pub(crate) fn pair(c: &Ctx<'_>, x: &Value) -> Result<(Value, Value)> {
    let xs = c.host.tuple_items(x)?;
    let n = xs.len();
    if n != 2 {
        return Err(bela_core::Error::InvalidArgument(format!("expected tuple of length 2, but got tuple of length {n}")).into());
    }
    Ok((xs[0].clone(), xs[1].clone()))
}
pub(crate) fn text_arg(c: &Ctx<'_>, x: &Value, argument: &str) -> Result<String> {
    if let Value::Str(s) = x { return Ok(s.to_string()); }
    if let Some(s) = c.host.str_arg(x) { return Ok(s); }
    let name = c.host.class_identity(&c.host.class_of(x)?)?.info()?.qualname;
    let from = if c.host.same_object(x, &Value::None) { "'None'".to_owned() } else { format!("'{name}' object") };
    Err(bela_core::Error::Type(format!("argument '{argument}': {from} is not an instance of 'str'")).into())
}
pub(crate) fn require_list(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if instance(c, &value, "builtins", "list")? { return Ok(value); }
    let name = c.host.class_identity(&c.host.class_of(&value)?)?.info()?.qualname;
    let from = if c.host.same_object(&value, &Value::None) { "'None'".to_owned() } else { format!("'{name}' object") };
    Err(bela_core::Error::Type(format!("{from} is not an instance of 'list'")).into())
}
pub(crate) fn unsigned(c: &Ctx<'_>, x: &Value, name: &str) -> Result<usize> {
    let i = c.index_big(x, name)?;
    let message = if i.sign() == num_bigint::Sign::Minus { "can't convert negative int to unsigned" }
        else { "int too big to convert" };
    i.to_usize().ok_or_else(|| bela_core::Error::Overflow(message.into()).into())
}
pub(crate) fn str_value(c: &Ctx<'_>, x: &Value) -> Result<Value> {
    Ok(Value::str(&c.host.to_str(x)?))
}
