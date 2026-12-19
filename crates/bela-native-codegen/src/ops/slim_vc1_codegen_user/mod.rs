//! User token constructor protocol and field/default traversal.
use super::slim_vc1_codegen_printing::{self as views, Codec as ViewCodec};
use crate::object::{attr, base, dict, iter, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Ctx, Result, Value};
use bela_codegen::prelude::*;
use bela_core::{Error, Node};

pub trait Codec {
    fn view(&self) -> &dyn ViewCodec;
    fn basic_new(&self, c: &Ctx<'_>) -> Result<Value>;
    fn subclass(&self, c: &Ctx<'_>, class: &Value, base: &Value) -> Result<bool>;
    fn copy_dict(&self, c: &Ctx<'_>, value: &Value) -> Result<Value>;
    fn expression(&self, c: &Ctx<'_>, expression: bela_core::Expr) -> Result<Value>;
    fn hidden_text(&self, c: &Ctx<'_>, value: &Value) -> Result<String>;
    fn keys(&self, c: &Ctx<'_>, value: &Value) -> Result<Vec<String>>;
}
pub struct NativeCodec;
impl Codec for NativeCodec {
    fn view(&self) -> &dyn ViewCodec {
        &views::NativeCodec
    }
    fn basic_new(&self, c: &Ctx<'_>) -> Result<Value> {
        attr::get(
            c,
            &base::global_value(c, "sympy.core.basic", "Basic", Value::Class("Basic".into()))?,
            "__new__",
        )
    }
    fn subclass(&self, c: &Ctx<'_>, class: &Value, base: &Value) -> Result<bool> {
        c.host.subclass_of(class, base)
    }
    fn copy_dict(&self, c: &Ctx<'_>, value: &Value) -> Result<Value> {
        if c.host.exports_containers() {
            return attr::call(c, value, "copy", vec![]);
        }
        let result = dict::new(dict::Flavor::Dict);
        let items = iter::of(c, &attr::call(c, value, "items", vec![])?)?;
        while let Some(pair) = c.host.next_item(&items)? {
            dict::set_item(
                c,
                &result,
                slot::get_item(c, &pair, &Value::int(0))?,
                slot::get_item(c, &pair, &Value::int(1))?,
            )?;
        }
        Ok(Value::Shared(result.object()))
    }
    fn expression(&self, _: &Ctx<'_>, expression: bela_core::Expr) -> Result<Value> {
        Ok(Value::Expr(expression))
    }
    fn hidden_text(&self, c: &Ctx<'_>, value: &Value) -> Result<String> {
        c.host.to_str(value)
    }
    fn keys(&self, c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
        self.view()
            .strings(c, &attr::call(c, value, "keys", vec![])?)
    }
}
fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn new_dict(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.dictionary(vec![])
    } else {
        Ok(Value::Shared(dict::new(dict::Flavor::Dict).object()))
    }
}
fn item(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    slot::get_item(c, value, &Value::str(name))
}
pub fn construct(
    c: &Ctx<'_>,
    class: &Value,
    args: &[Value],
    kwargs: &Value,
    codec: &dyn Codec,
) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Class(name) = class
        && !bela_codegen::CodegenClass::ALL
            .iter()
            .any(|kind| kind.name() == name.as_ref())
    {
        return Err(Error::NotImplemented(
            "C API cannot construct an unregistered runtime token class".into(),
        )
        .into());
    }
    let token = base::global_value(
        c,
        "sympy.codegen.ast",
        "Token",
        Value::Class("Token".into()),
    )?;
    let basic_new = codec.basic_new(c)?;
    if !codec.subclass(c, class, &token)? {
        let mut values = vec![class.clone()];
        values.extend(args.iter().cloned());
        return c.host.call_kw_preserving(&basic_new, values, vec![]);
    }
    if args.len() == 1
        && (none(c, kwargs) || slot::len(c, kwargs)? == 0)
        && c.host.instance_of(&args[0], class)?
    {
        return Ok(args[0].clone());
    }
    let fields = codec.view().strings(c, &attr::get(c, class, "_fields")?)?;
    let defaults = attr::get(c, class, "defaults")?;
    let hidden = codec
        .view()
        .strings(c, &attr::get(c, class, "not_in_args")?)?;
    if args.len() > fields.len() {
        return Err(Error::InvalidArgument(format!(
            "Too many arguments ({}), expected at most {}",
            args.len(),
            fields.len()
        ))
        .into());
    }
    let kwargs = if none(c, kwargs) {
        new_dict(c)?
    } else {
        codec.copy_dict(c, kwargs)?
    };
    let none_token = codec.expression(c, c.core.none_token())?;
    let construct = |name: &str, arg: Value| -> Result<Value> {
        if c.host.eq(&arg, &Value::None)? || none(c, &arg) {
            return Ok(item(c, &defaults, name).unwrap_or_else(|_| none_token.clone()));
        }
        if let Ok(expression) = c.convert(&arg) {
            if matches!(expression.node(), Node::Symbol(symbol) if symbol.dummy_index().is_some()) {
                return Ok(arg);
            }
        }
        match c
            .host
            .optional_attribute(class, &format!("_construct_{name}"))?
        {
            Some(constructor) => c.host.call_kw_preserving(&constructor, vec![arg], vec![]),
            None => Ok(arg),
        }
    };
    let mut values = Vec::new();
    for (name, arg) in fields.iter().zip(args) {
        if slot::contains(c, &kwargs, &Value::str(name))? {
            return Err(Error::Type(format!("Got multiple values for attribute '{name}'")).into());
        }
        values.push(construct(name, arg.clone())?);
    }
    for name in &fields[args.len()..] {
        let arg = if slot::contains(c, &kwargs, &Value::str(name))? {
            let value = item(c, &kwargs, name)?;
            slot::del_item(c, &kwargs, &Value::str(name))?;
            value
        } else if let Ok(value) = item(c, &defaults, name) {
            value
        } else {
            return Err(Error::Type(format!(
                "No value for '{name}' given and attribute has no default"
            ))
            .into());
        };
        values.push(construct(name, arg)?);
    }
    if slot::len(c, &kwargs)? != 0 {
        return Err(Error::InvalidArgument(format!(
            "Unknown keyword arguments: {}",
            codec.keys(c, &kwargs)?.join(" ")
        ))
        .into());
    }
    let mut args = vec![class.clone()];
    let mut hidden_args = Vec::new();
    for (name, value) in fields.iter().zip(values) {
        if hidden.contains(name) {
            hidden_args.push(codec.expression(c, c.core.str_atom(&codec.hidden_text(c, &value)?))?);
        } else {
            args.push(value);
        }
    }
    args.extend(hidden_args);
    c.host.call_kw_preserving(&basic_new, args, vec![])
}
pub fn is_atom(c: &Ctx<'_>, object: &Value, codec: &dyn ViewCodec) -> Result<bool> {
    if !c.host.exports_containers()
        && let Value::Expr(expression) = object
        && let Some(class) = bela_codegen::codegen_class(expression)
    {
        return Ok(bela_codegen::fields::fields(class).is_empty());
    }
    let class = codec.class(c, object)?.0;
    Ok(slot::len(c, &attr::get(c, &class, "_fields")?)? == 0)
}
pub static CONSTRUCT: Op = Op::function(
    "_slim_vc1_codegen_user_new",
    "sympy_bela._runtime._slim_vc1_codegen_user_new",
    &[
        pos("class_", Ty::Any),
        pos("kwargs", Ty::Any),
        varargs("args", Ty::Any),
    ],
    Ty::Any,
    |c, a| construct(c, &a.value(0), &a.varargs, &a.value(1), &NativeCodec),
)
.borrow_objects();
pub static IS_ATOM: Op = Op::function(
    "_slim_vc1_codegen_is_atom",
    "sympy_bela._runtime._slim_vc1_codegen_is_atom",
    &[pos("object", Ty::Any)],
    Ty::Truthy,
    |c, a| Ok(Value::Bool(is_atom(c, &a.value(0), &views::NativeCodec)?)),
)
.borrow_objects();
crate::register_ops! { CONSTRUCT, IS_ATOM }
