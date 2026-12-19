//! Token repr traversal, keeping printer callbacks and indentation live.
use crate::{Ctx, Result, Value};
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use bela_codegen::legacy;

pub trait Codec {
    fn string(&self, c: &Ctx<'_>, value: &Value) -> Result<String>;
    fn strings(&self, c: &Ctx<'_>, value: &Value) -> Result<Vec<String>>;
    fn integer(&self, c: &Ctx<'_>, value: &Value) -> Result<i64>;
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>>;
    fn class(&self, c: &Ctx<'_>, value: &Value) -> Result<(Value, String)>;
    fn is_tuple(&self, c: &Ctx<'_>, value: &Value) -> Result<bool>;
    fn is_string(&self, c: &Ctx<'_>, value: &Value) -> Result<bool>;
}
pub struct NativeCodec;
impl Codec for NativeCodec {
    fn string(&self, c: &Ctx<'_>, value: &Value) -> Result<String> { c.string(value, "value") }
    fn strings(&self, c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
        let iterator = iter::of(c, value)?; let mut result = Vec::new();
        while let Some(value) = self.next(c, &iterator)? { result.push(self.string(c, &value)?); }
        Ok(result)
    }
    fn integer(&self, c: &Ctx<'_>, value: &Value) -> Result<i64> { c.index(value, "indent_level") }
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> { c.host.next_item(iterator) }
    fn class(&self, c: &Ctx<'_>, value: &Value) -> Result<(Value, String)> { Ok((base::type_of(c, value)?, c.host.type_name(value))) }
    fn is_tuple(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> {
        c.host.instance_of(value, &base::global_value(c, "sympy.core.containers", "Tuple", Value::Class("Tuple".into()))?)
    }
    fn is_string(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> { Ok(c.host.native_expression(value)?.is_none() && c.string_value(value).is_some()) }
}
fn item(c: &Ctx<'_>, object: &Value, key: &str) -> Result<Value> { slot::get_item(c, object, &Value::str(key)) }
fn indent_level(c: &Ctx<'_>, printer: &Value, codec: &dyn Codec) -> Result<i64> {
    let context = attr::get(c, printer, "_context")?;
    match item(c, &context, "indent_level") { Ok(value) => codec.integer(c, &value), Err(_) => Ok(0) }
}
fn with_indent<T>(c: &Ctx<'_>, printer: &Value, level: i64, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let context = attr::get(c, printer, "_context")?;
    let old = item(c, &context, "indent_level").ok();
    slot::set_item(c, &context, Value::str("indent_level"), Value::int(level))?;
    let result = f();
    match old {
        Some(value) => slot::set_item(c, &context, Value::str("indent_level"), value)?,
        None => slot::del_item(c, &context, &Value::str("indent_level"))?,
    }
    result
}
fn indented(c: &Ctx<'_>, object: &Value, printer: &Value, key: &str, value: &Value, codec: &dyn Codec) -> Result<String> {
    let level = indent_level(c, printer, codec)?;
    let joiner = codec.string(c, &attr::call(c, object, "_joiner", vec![Value::str(key), Value::int(level)])?)?;
    let token = base::global_value(c, "sympy.codegen.ast", "Token", Value::Class("Token".into()))?;
    let print = |value: &Value| -> Result<String> {
        let result = if c.host.instance_of(value, &token)? {
            attr::call_kw(c, printer, "_print", vec![value.clone()], vec![("joiner".into(), Value::str(&joiner))])?
        } else { attr::call(c, printer, "_print", vec![value.clone()])? };
        codec.string(c, &result)
    };
    if codec.is_tuple(c, value)? {
        let args = attr::get(c, value, "args")?; let args = iter::of(c, &args)?; let mut parts = Vec::new();
        while let Some(value) = codec.next(c, &args)? { parts.push(print(&value)?); }
        let indented = slot::contains(c, &attr::get(c, object, "indented_args")?, &Value::str(key))?;
        return Ok(legacy::repr_tuple(&parts, &joiner, level, indented));
    }
    print(value)
}
pub fn sympyrepr(c: &Ctx<'_>, object: &Value, printer: &Value, joiner: &str, codec: &dyn Codec) -> Result<String> {
    let (class, name) = codec.class(c, object)?;
    let block = base::global_value(c, "sympy.codegen.ast", "CodeBlock", Value::Class("CodeBlock".into()))?;
    if c.host.instance_of(object, &block)? {
        let level = indent_level(c, printer, codec)?;
        let args = iter::of(c, &attr::get(c, object, "args")?)?; let mut parts = Vec::new();
        while let Some(value) = codec.next(c, &args)? { parts.push(codec.string(c, &attr::call(c, printer, "_print", vec![value])?)?); }
        return Ok(legacy::repr_block(&name, level, &parts));
    }
    let fields = codec.strings(c, &attr::get(c, &class, "_fields")?)?;
    let defaults = attr::get(c, &class, "defaults")?;
    let indented_args = attr::get(c, &class, "indented_args")?;
    let level = indent_level(c, printer, codec)?; let mut parts = Vec::new();
    for (index, key) in fields.iter().enumerate() {
        let value = attr::get(c, object, key)?;
        if slot::contains(c, &defaults, &Value::str(key))? && c.host.eq(&value, &item(c, &defaults, key)?)? { continue; }
        let next_level = if slot::contains(c, &indented_args, &Value::str(key))? { level + 4 } else { 0 };
        let printed = with_indent(c, printer, next_level, || {
            if codec.is_string(c, &value)? { return codec.string(c, &attr::call(c, printer, "_print", vec![value])?); }
            indented(c, object, printer, key, &value, codec)
        })?;
        parts.push(legacy::repr_field(index, key, &printed));
    }
    Ok(legacy::repr_token(&name, &parts, joiner))
}
pub static REPR: Op = Op::function("_slim_vc1_codegen_sympyrepr", "sympy_bela._runtime._slim_vc1_codegen_sympyrepr",
    &[pos("object", Ty::Any), pos("printer", Ty::Any), pos("joiner", Ty::Str)], Ty::Str,
    |c, a| Ok(Value::str(&sympyrepr(c, &a.value(0), &a.value(1), &c.string(&a.value(2), "joiner")?, &NativeCodec)?))).borrow_objects();
crate::register_ops! { REPR }
